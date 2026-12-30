//! إعادة بناء حجمية: الشبكة ← حقل مسافة مؤشّر ← سطح جديد متجانس. ومنه الدمج والطرح والتقاطع.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
pub enum Boolean { Union, Difference, Intersect }

struct Field {
    lo: V3,
    h: f32,
    n: [usize; 3],
    d: Vec<f32>,
}

impl Field {
    #[inline]
    fn at(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.n[1] + y) * self.n[0] + x
    }
    #[inline]
    fn point(&self, x: usize, y: usize, z: usize) -> V3 {
        [self.lo[0] + x as f32 * self.h, self.lo[1] + y as f32 * self.h, self.lo[2] + z as f32 * self.h]
    }
}

/// مسافة نقطة لمثلث (مربعة)
fn tri_dist2(p: V3, a: V3, b: V3, c: V3) -> f32 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let q = 'q: {
        if d1 <= 0.0 && d2 <= 0.0 { break 'q a; }
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        if d3 >= 0.0 && d4 <= d3 { break 'q b; }
        let vc = d1 * d4 - d3 * d2;
        if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 { break 'q add(a, mul(ab, d1 / (d1 - d3))); }
        let cp = sub(p, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        if d6 >= 0.0 && d5 <= d6 { break 'q c; }
        let vb = d5 * d2 - d1 * d6;
        if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 { break 'q add(a, mul(ac, d2 / (d2 - d6))); }
        let va = d3 * d6 - d5 * d4;
        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            break 'q add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
        }
        let k = 1.0 / (va + vb + vc);
        add(a, add(mul(ab, vb * k), mul(ac, vc * k)))
    };
    let d = sub(p, q);
    dot(d, d)
}

/// حقل مسافة: سالب جوّه الشبكة. الإشارة برقم اللف على خط باتجاه X،
/// حتى القطع المتداخلة تندمج وما يصير مكان التداخل فراغ.
fn field(m: &Mesh, lo: V3, h: f32, n: [usize; 3]) -> Field {
    let far = h * 4.0;
    let mut f = Field { lo, h, n, d: vec![far; n[0] * n[1] * n[2]] };
    let mut hits: Vec<Vec<(f32, i32)>> = vec![Vec::new(); n[1] * n[2]];
    let cell = |v: f32, a: usize| (((v - lo[a]) / h).floor().max(0.0) as usize).min(n[a] - 1);
    for t in &m.tris {
        let [a, b, c] = t.map(|v| m.pos[v as usize]);
        let tl = [0, 1, 2].map(|i| a[i].min(b[i]).min(c[i]));
        let th = [0, 1, 2].map(|i| a[i].max(b[i]).max(c[i]));
        let from = [0, 1, 2].map(|i| cell(tl[i] - 2.0 * h, i));
        let to = [0, 1, 2].map(|i| cell(th[i] + 2.0 * h, i));
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                for x in from[0]..=to[0] {
                    let i = f.at(x, y, z);
                    let d = tri_dist2(f.point(x, y, z), a, b, c).sqrt();
                    if d < f.d[i] {
                        f.d[i] = d;
                    }
                }
                // تقاطع خط (y,z) ويا المثلث — بإزاحة صغيرة حتى ما يمر على حافة بالضبط
                let py = lo[1] + y as f32 * h + h * 1.3e-3;
                let pz = lo[2] + z as f32 * h + h * 0.7e-3;
                let e = |p: V3, q: V3| (q[1] - p[1]) as f64 * (pz - p[2]) as f64 - (q[2] - p[2]) as f64 * (py - p[1]) as f64;
                let (w0, w1, w2) = (e(b, c), e(c, a), e(a, b));
                if (w0 > 0.0 && w1 > 0.0 && w2 > 0.0) || (w0 < 0.0 && w1 < 0.0 && w2 < 0.0) {
                    let s = w0 + w1 + w2;
                    let x = (w0 * a[0] as f64 + w1 * b[0] as f64 + w2 * c[0] as f64) / s;
                    hits[z * n[1] + y].push((x as f32, if s > 0.0 { 1 } else { -1 }));
                }
            }
        }
    }
    for z in 0..n[2] {
        for y in 0..n[1] {
            let row = &mut hits[z * n[1] + y];
            row.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let mut k = 0;
            let mut winding = 0;
            for x in 0..n[0] {
                let px = lo[0] + x as f32 * h;
                while k < row.len() && row[k].0 < px {
                    winding += row[k].1;
                    k += 1;
                }
                if winding != 0 {
                    let i = f.at(x, y, z);
                    f.d[i] = -f.d[i];
                }
            }
        }
    }
    f
}

/// وجه خلية بزاويتين متقابلتين جوّه وزاويتين برّه يطلّع حافة يشترك بيها أربع أوجه،
/// فنقلب إشارة أضعف زاوية لحد ما يختفي الالتباس
fn unambiguous(f: &mut Field) {
    let n = f.n;
    let step = [1, n[0], n[0] * n[1]];
    for _ in 0..16 {
        let mut fixed = 0;
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    let c = [x, y, z];
                    for axis in 0..3 {
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        if c[u] + 1 >= n[u] || c[v] + 1 >= n[v] {
                            continue;
                        }
                        let i = f.at(x, y, z);
                        let q = [i, i + step[u], i + step[u] + step[v], i + step[v]];
                        let s = q.map(|k| f.d[k] < 0.0);
                        if s[0] == s[2] && s[1] == s[3] && s[0] != s[1] {
                            let k = *q.iter().min_by(|&&a, &&b| f.d[a].abs().total_cmp(&f.d[b].abs())).unwrap();
                            f.d[k] = if f.d[k] < 0.0 { f.h * 1e-3 } else { -f.h * 1e-3 };
                            fixed += 1;
                        }
                    }
                }
            }
        }
        if fixed == 0 {
            break;
        }
    }
}

/// سطح من الحقل (surface nets): رأس بكل خلية يقطعها السطح، ووجه رباعي لكل حافة تتغير إشارتها
fn surface(f: &Field) -> Mesh {
    let mut pos: Vec<V3> = Vec::new();
    let mut ids: HashMap<usize, u32> = HashMap::new();
    let n = f.n;
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let corner = |i: usize| f.d[f.at(x + (i & 1), y + ((i >> 1) & 1), z + ((i >> 2) & 1))];
                let inside = (0..8).filter(|&i| corner(i) < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let mut sum = [0.0; 3];
                let mut count = 0.0;
                for a in 0..8 {
                    for bit in [1usize, 2, 4] {
                        if a & bit != 0 {
                            continue;
                        }
                        let (da, db) = (corner(a), corner(a | bit));
                        if (da < 0.0) == (db < 0.0) {
                            continue;
                        }
                        let t = da / (da - db);
                        let pa = f.point(x + (a & 1), y + ((a >> 1) & 1), z + ((a >> 2) & 1));
                        let b = a | bit;
                        let pb = f.point(x + (b & 1), y + ((b >> 1) & 1), z + ((b >> 2) & 1));
                        sum = add(sum, lerp(pa, pb, t));
                        count += 1.0;
                    }
                }
                ids.insert(f.at(x, y, z), pos.len() as u32);
                pos.push(mul(sum, 1.0 / count));
            }
        }
    }
    let mut tris = Vec::new();
    let mut diagonals = std::collections::HashSet::new();
    for z in 1..n[2] - 1 {
        for y in 1..n[1] - 1 {
            for x in 1..n[0] - 1 {
                let d0 = f.d[f.at(x, y, z)];
                for axis in 0..3 {
                    let mut e = [x, y, z];
                    e[axis] += 1;
                    if e[axis] >= n[axis] || (d0 < 0.0) == (f.d[f.at(e[0], e[1], e[2])] < 0.0) {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let quad = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[du, dv]| {
                        let mut c = [x, y, z];
                        c[u] -= 1 - du;
                        c[v] -= 1 - dv;
                        ids.get(&f.at(c[0], c[1], c[2])).copied()
                    });
                    let [Some(a), Some(b), Some(c), Some(d)] = quad else { continue };
                    let q = if d0 < 0.0 { [a, b, c, d] } else { [a, d, c, b] };
                    // القطر الأقصر يعطي مثلثات أحسن
                    if dist(pos[q[0] as usize], pos[q[2] as usize]) <= dist(pos[q[1] as usize], pos[q[3] as usize]) {
                        tris.push([q[0], q[1], q[2]]);
                        tris.push([q[0], q[2], q[3]]);
                        diagonals.insert((q[0].min(q[2]), q[0].max(q[2])));
                    } else {
                        tris.push([q[1], q[2], q[3]]);
                        tris.push([q[1], q[3], q[0]]);
                        diagonals.insert((q[1].min(q[3]), q[1].max(q[3])));
                    }
                }
            }
        }
    }
    let mut out = Mesh::new(pos, tris);
    out.hidden = diagonals;
    out
}

fn frame(lo: V3, hi: V3, voxel: f32) -> (V3, f32, [usize; 3]) {
    let size = sub(hi, lo);
    // حد أقصى للخلايا حتى ما تخلص الذاكرة
    let h = voxel.max((size[0].max(size[1]).max(size[2])) / 220.0).max(1e-4);
    let lo = sub(lo, [h * 2.5; 3]);
    let n = [0, 1, 2].map(|i| (size[i] / h) as usize + 7);
    (lo, h, n)
}

/// ينقل القناع ومجموعات الأوجه من الشبكة القديمة لأقرب مكان بالجديدة
fn carry(old: &Mesh, new: &mut Mesh, reach: f32) {
    if old.mask.iter().all(|&k| k == 0.0) {
        return;
    }
    let mut near = Vec::new();
    for v in 0..new.pos.len() {
        old.within(new.pos[v], reach, &mut near);
        if let Some(&u) = near.iter().min_by(|&&a, &&b| {
            dist(old.pos[a as usize], new.pos[v]).total_cmp(&dist(old.pos[b as usize], new.pos[v]))
        }) {
            new.mask[v] = old.mask[u as usize];
        }
    }
}

/// شبكة رباعية بالكامل (الأقطار مخفية). مو موجهة حسب شكل العضلات
pub fn quad(m: &Mesh, size: f32) -> Mesh {
    voxel(m, size)
}

/// إعادة بناء مثلثة (بدون أوجه رباعية)
pub fn voxel(m: &Mesh, size: f32) -> Mesh {
    let (lo, hi) = m.bounds();
    let (lo, h, n) = frame(lo, hi, size);
    let mut f = field(m, lo, h, n);
    unambiguous(&mut f);
    let mut out = surface(&f);
    carry(m, &mut out, h * 3.0);
    out
}

pub fn boolean(a: &Mesh, b: &Mesh, op: Boolean, size: f32) -> Mesh {
    let (al, ah) = a.bounds();
    let (bl, bh) = b.bounds();
    let lo = [0, 1, 2].map(|i| al[i].min(bl[i]));
    let hi = [0, 1, 2].map(|i| ah[i].max(bh[i]));
    let (lo, h, n) = frame(lo, hi, size);
    let mut fa = field(a, lo, h, n);
    let fb = field(b, lo, h, n);
    for (x, &y) in fa.d.iter_mut().zip(&fb.d) {
        *x = match op {
            Boolean::Union => x.min(y),
            Boolean::Difference => x.max(-y),
            Boolean::Intersect => x.max(y),
        };
    }
    unambiguous(&mut fa);
    surface(&fa)
}
