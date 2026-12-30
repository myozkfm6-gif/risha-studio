//! نواة نحت «بُعد»: كرة مكعبية ملحومة، شبكة مكانية للبحث، فرشتين، وتحديث جزئي.
use std::collections::HashMap;

pub const CHUNK: usize = 512; // رؤوس بكل قطعة رفع للمعالج الرسومي
const G: usize = 32; // خلايا الشبكة المكانية بكل محور
const LO: f32 = -2.0;
const CELL: f32 = 4.0 / G as f32;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush { Draw, Smooth }

pub struct Mesh {
    pub pos: Vec<[f32; 3]>,
    pub nrm: Vec<[f32; 3]>,
    pub tris: Vec<[u32; 3]>,
    nb_at: Vec<u32>, nb: Vec<u32>, // الجيران
    vt_at: Vec<u32>, vt: Vec<u32>, // مثلثات كل رأس
    cells: Vec<Vec<u32>>,
    cell_of: Vec<u32>,
    mark: Vec<u32>,
    stamp: u32,
}

pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: [f32; 3], k: f32) -> [f32; 3] { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn norm(a: [f32; 3]) -> [f32; 3] { let l = dot(a, a).sqrt(); if l > 1e-12 { mul(a, 1.0 / l) } else { [0.0, 0.0, 1.0] } }
fn axis(v: f32) -> usize { (((v - LO) / CELL) as isize).clamp(0, G as isize - 1) as usize }
fn cell(p: [f32; 3]) -> u32 { (axis(p[0]) + G * (axis(p[1]) + G * axis(p[2]))) as u32 }

fn csr(n: usize, pairs: &mut Vec<(u32, u32)>) -> (Vec<u32>, Vec<u32>) {
    pairs.sort_unstable();
    pairs.dedup();
    let mut at = vec![0u32; n + 1];
    for &(a, _) in pairs.iter() { at[a as usize + 1] += 1; }
    for i in 0..n { at[i + 1] += at[i]; }
    (at, pairs.iter().map(|p| p.1).collect())
}

impl Mesh {
    /// كرة نصف قطرها 1 من مكعب مقسم `n`×`n` لكل وجه: المثلثات = 12·n².
    pub fn sphere(n: usize) -> Mesh {
        let n = n.clamp(2, 256) as i32;
        let mut ids: HashMap<[i32; 3], u32> = HashMap::new();
        let (mut pos, mut tris) = (Vec::new(), Vec::new());
        // لكل وجه: المحور الثابت وقيمته، ومحورين يمشون بحيث المثلثات تباوع لبرّه
        for (a, side) in [(0, 1), (0, -1), (1, 1), (1, -1), (2, 1), (2, -1)] {
            let (mut u, mut v) = ((a + 1) % 3, (a + 2) % 3);
            if side < 0 { std::mem::swap(&mut u, &mut v); }
            let mut face = vec![0u32; ((n + 1) * (n + 1)) as usize];
            for j in 0..=n {
                for i in 0..=n {
                    let mut k = [0i32; 3];
                    k[a] = side * n;
                    k[u] = 2 * i - n;
                    k[v] = 2 * j - n;
                    face[(j * (n + 1) + i) as usize] = *ids.entry(k).or_insert_with(|| {
                        // tan يوزع النقاط بالتساوي أكثر على الكرة
                        let p = k.map(|c| (c as f32 / n as f32 * std::f32::consts::FRAC_PI_4).tan());
                        pos.push(norm(p));
                        pos.len() as u32 - 1
                    });
                }
            }
            for j in 0..n {
                for i in 0..n {
                    let q = |i: i32, j: i32| face[(j * (n + 1) + i) as usize];
                    tris.push([q(i, j), q(i + 1, j), q(i + 1, j + 1)]);
                    tris.push([q(i, j), q(i + 1, j + 1), q(i, j + 1)]);
                }
            }
        }
        let count = pos.len();
        let mut e = Vec::with_capacity(tris.len() * 6);
        let mut t = Vec::with_capacity(tris.len() * 3);
        for (ti, tri) in tris.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (tri[k], tri[(k + 1) % 3]);
                e.push((a, b));
                e.push((b, a));
                t.push((a, ti as u32));
            }
        }
        let (nb_at, nb) = csr(count, &mut e);
        let (vt_at, vt) = csr(count, &mut t);
        let mut cells = vec![Vec::new(); G * G * G];
        let cell_of: Vec<u32> = pos.iter().map(|&p| cell(p)).collect();
        for (i, &c) in cell_of.iter().enumerate() { cells[c as usize].push(i as u32); }
        let nrm = pos.clone();
        Mesh { pos, nrm, tris, nb_at, nb, vt_at, vt, cells, cell_of, mark: vec![0; count], stamp: 0 }
    }

    /// أقرب تقاطع للشعاع ويا السطح (الأوجه المواجهة بس).
    pub fn raycast(&self, o: [f32; 3], d: [f32; 3]) -> Option<[f32; 3]> {
        let mut best = f32::MAX;
        for t in &self.tris {
            let a = self.pos[t[0] as usize];
            let e1 = sub(self.pos[t[1] as usize], a);
            let e2 = sub(self.pos[t[2] as usize], a);
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det < 1e-9 { continue; }
            let s = sub(o, a);
            let u = dot(s, p);
            if u < 0.0 || u > det { continue; }
            let q = cross(s, e1);
            let v = dot(d, q);
            if v < 0.0 || u + v > det { continue; }
            let hit = dot(e2, q) / det;
            if hit > 0.0 && hit < best { best = hit; }
        }
        (best < f32::MAX).then(|| add(o, mul(d, best)))
    }

    fn within(&self, c: [f32; 3], r: f32, out: &mut Vec<(u32, f32)>) {
        let lo = [axis(c[0] - r), axis(c[1] - r), axis(c[2] - r)];
        let hi = [axis(c[0] + r), axis(c[1] + r), axis(c[2] + r)];
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    for &i in &self.cells[x + G * (y + G * z)] {
                        let d = sub(self.pos[i as usize], c);
                        let q = dot(d, d) / (r * r);
                        if q < 1.0 { out.push((i, (1.0 - q) * (1.0 - q))); } // تناقص ناعم للأطراف
                    }
                }
            }
        }
    }

    fn dab(&mut self, c: [f32; 3], r: f32, strength: f32, kind: Brush, moved: &mut Vec<u32>) {
        let mut hit = Vec::new();
        self.within(c, r, &mut hit);
        if hit.is_empty() { return; }
        match kind {
            Brush::Draw => {
                let mut n = [0.0; 3];
                for &(i, w) in &hit { n = add(n, mul(self.nrm[i as usize], w)); }
                let step = mul(norm(n), r * 0.12 * strength);
                for &(i, w) in &hit { self.pos[i as usize] = add(self.pos[i as usize], mul(step, w)); }
            }
            Brush::Smooth => {
                let next: Vec<[f32; 3]> = hit.iter().map(|&(i, w)| {
                    let i = i as usize;
                    let ring = &self.nb[self.nb_at[i] as usize..self.nb_at[i + 1] as usize];
                    let mut avg = [0.0; 3];
                    for &j in ring { avg = add(avg, self.pos[j as usize]); }
                    avg = mul(avg, 1.0 / ring.len() as f32);
                    add(self.pos[i], mul(sub(avg, self.pos[i]), (w * strength).min(1.0)))
                }).collect();
                for (&(i, _), p) in hit.iter().zip(next) { self.pos[i as usize] = p; }
            }
        }
        moved.extend(hit.iter().map(|h| h.0));
    }

    /// ضربة فرشاة. ترجع أرقام القطع الي تغيرت حتى تنرفع هي بس.
    pub fn stroke(&mut self, c: [f32; 3], r: f32, strength: f32, kind: Brush, mirror: bool) -> Vec<u32> {
        let mut moved = Vec::new();
        self.dab(c, r, strength, kind, &mut moved);
        if mirror && c[0].abs() > 1e-4 { self.dab([-c[0], c[1], c[2]], r, strength, kind, &mut moved); }
        // انقل الرؤوس لخلاياها الجديدة
        for &i in &moved {
            let now = cell(self.pos[i as usize]);
            let was = self.cell_of[i as usize];
            if now != was {
                let v = &mut self.cells[was as usize];
                if let Some(k) = v.iter().position(|&x| x == i) { v.swap_remove(k); }
                self.cells[now as usize].push(i);
                self.cell_of[i as usize] = now;
            }
        }
        // العموديات: الرؤوس المتحركة وجيرانها
        self.stamp += 1;
        let mut dirty = Vec::new();
        for &i in &moved {
            let i = i as usize;
            for &j in std::iter::once(&(i as u32)).chain(&self.nb[self.nb_at[i] as usize..self.nb_at[i + 1] as usize]) {
                if self.mark[j as usize] != self.stamp {
                    self.mark[j as usize] = self.stamp;
                    dirty.push(j);
                }
            }
        }
        for &i in &dirty {
            let i = i as usize;
            let mut n = [0.0; 3];
            for &t in &self.vt[self.vt_at[i] as usize..self.vt_at[i + 1] as usize] {
                let [a, b, c] = self.tris[t as usize];
                let a = self.pos[a as usize];
                n = add(n, cross(sub(self.pos[b as usize], a), sub(self.pos[c as usize], a)));
            }
            self.nrm[i] = norm(n);
        }
        let mut chunks: Vec<u32> = dirty.iter().map(|&i| i / CHUNK as u32).collect();
        chunks.sort_unstable();
        chunks.dedup();
        chunks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn len(a: [f32; 3]) -> f32 { dot(a, a).sqrt() }

    #[test]
    fn sphere_is_welded_closed_and_outward() {
        for n in [2, 8, 41] {
            let m = Mesh::sphere(n);
            assert_eq!(m.tris.len(), 12 * n * n);
            assert_eq!(m.pos.len(), 6 * n * n + 2);
            let mut edges = HashMap::new();
            for t in &m.tris {
                for k in 0..3 { *edges.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1; }
                let [a, b, c] = t.map(|i| m.pos[i as usize]);
                assert!(dot(cross(sub(b, a), sub(c, a)), add(a, add(b, c))) > 0.0, "وجه مقلوب");
            }
            for (&(a, b), &k) in &edges { assert_eq!((k, edges.get(&(b, a))), (1, Some(&1))); }
        }
    }

    #[test]
    fn ray_hits_front_and_misses_outside() {
        let m = Mesh::sphere(16);
        let h = m.raycast([0.1, 0.2, 5.0], [0.0, 0.0, -1.0]).unwrap();
        assert!((len(h) - 1.0).abs() < 0.02 && h[2] > 0.0);
        assert!(m.raycast([3.0, 0.0, 5.0], [0.0, 0.0, -1.0]).is_none());
    }

    #[test]
    fn draw_raises_only_near_and_mirrors() {
        let mut m = Mesh::sphere(32);
        let c = m.raycast([0.5, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
        let chunks = m.stroke(c, 0.25, 1.0, Brush::Draw, true);
        assert!(!chunks.is_empty());
        let top = |x: f32| m.pos.iter().filter(|p| len(sub(**p, [x, c[1], c[2]])) < 0.15).map(|&p| len(p)).fold(0.0, f32::max);
        assert!(top(c[0]) > 1.01 && top(-c[0]) > 1.01);
        assert!(m.pos.iter().filter(|p| p[2] < 0.0).all(|&p| (len(p) - 1.0).abs() < 1e-4));
    }

    #[test]
    fn smooth_lowers_a_bump_and_grid_stays_consistent() {
        let mut m = Mesh::sphere(32);
        let c = [0.0, 0.0, 1.0];
        for _ in 0..20 { m.stroke(c, 0.2, 1.0, Brush::Draw, false); }
        let height = |m: &Mesh| m.pos.iter().map(|&p| len(p)).fold(0.0, f32::max);
        let before = height(&m);
        for _ in 0..40 { m.stroke(c, 0.6, 1.0, Brush::Smooth, false); }
        assert!(height(&m) < before);
        assert_eq!(m.cells.iter().map(Vec::len).sum::<usize>(), m.pos.len());
        assert!(m.pos.iter().enumerate().all(|(i, &p)| m.cell_of[i] == cell(p)));
    }
}
