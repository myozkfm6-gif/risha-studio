//! شبكة مثلثات عامة: الجوار، العموديات، شبكة مكانية للبحث، شعاع اللمس، والأشكال الأساسية.
use crate::math::*;
use std::collections::HashMap;

/// عدد الرؤوس بكل دفعة تنرفع لكرت الشاشة
pub const CHUNK: usize = 512;

/// قائمة مضغوطة: عناصر الفهرس i هي data[off[i]..off[i+1]]
#[derive(Clone, Default)]
pub struct Csr {
    off: Vec<u32>,
    data: Vec<u32>,
}

impl Csr {
    #[inline]
    pub fn get(&self, i: usize) -> &[u32] {
        &self.data[self.off[i] as usize..self.off[i + 1] as usize]
    }
}

/// شبكة مكانية بخلايا متساوية (تتحدث لكل رأس يتحرك)
#[derive(Clone, Default)]
struct Grid {
    min: V3,
    cell: f32,
    map: HashMap<[i32; 3], Vec<u32>>,
    of: Vec<[i32; 3]>,
}

impl Grid {
    fn key(&self, p: V3) -> [i32; 3] {
        [0, 1, 2].map(|i| ((p[i] - self.min[i]) / self.cell).floor() as i32)
    }
    fn update(&mut self, v: usize, p: V3) {
        let k = self.key(p);
        let old = self.of[v];
        if k == old {
            return;
        }
        if let Some(list) = self.map.get_mut(&old) {
            if let Some(i) = list.iter().position(|&x| x == v as u32) {
                list.swap_remove(i);
            }
        }
        self.map.entry(k).or_default().push(v as u32);
        self.of[v] = k;
    }
}

#[derive(Clone, Default)]
pub struct Mesh {
    pub pos: Vec<V3>,
    pub nor: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    /// 0 = حر، 1 = محمي تماماً
    pub mask: Vec<f32>,
    /// رقم مجموعة الأوجه لكل مثلث
    pub face_set: Vec<u32>,
    /// أقطار الأوجه الرباعية (ما تنرسم بالسلكي)
    pub hidden: std::collections::HashSet<(u32, u32)>,
    /// الألوان والخامات وUV
    pub paint: crate::paint::Paint,
    /// إذا المجسم منحني: نقاطه، والشبكة تنولد منها
    pub curve: Option<Box<crate::curve::Curve>>,
    pub near: Csr,
    pub faces: Csr,
    grid: Grid,
}

impl Mesh {
    pub fn new(pos: Vec<V3>, tris: Vec<[u32; 3]>) -> Mesh {
        let n = pos.len();
        let mut m = Mesh {
            nor: vec![[0.0; 3]; n],
            mask: vec![0.0; n],
            face_set: vec![0; tris.len()],
            pos,
            tris,
            ..Default::default()
        };
        m.rebuild();
        m
    }

    /// يعيد حساب الجوار والعموديات والشبكة المكانية بعد تغيير البنية
    pub fn rebuild(&mut self) {
        let n = self.pos.len();
        self.mask.resize(n, 0.0);
        self.nor.resize(n, [0.0; 3]);
        self.face_set.resize(self.tris.len(), 0);
        self.paint.fit(n, self.tris.len());

        let mut count = vec![0u32; n + 1];
        for t in &self.tris {
            for &v in t {
                count[v as usize + 1] += 1;
            }
        }
        for i in 0..n {
            count[i + 1] += count[i];
        }
        let mut at = count.clone();
        let mut data = vec![0u32; self.tris.len() * 3];
        for (f, t) in self.tris.iter().enumerate() {
            for &v in t {
                data[at[v as usize] as usize] = f as u32;
                at[v as usize] += 1;
            }
        }
        self.faces = Csr { off: count, data };

        let mut off = Vec::with_capacity(n + 1);
        let mut near = Vec::with_capacity(self.tris.len() * 3);
        let mut tmp: Vec<u32> = Vec::new();
        off.push(0);
        for v in 0..n {
            tmp.clear();
            for &f in self.faces.get(v) {
                tmp.extend(self.tris[f as usize].iter().copied().filter(|&u| u as usize != v));
            }
            tmp.sort_unstable();
            tmp.dedup();
            near.extend_from_slice(&tmp);
            off.push(near.len() as u32);
        }
        self.near = Csr { off, data: near };

        for v in 0..n {
            self.nor[v] = self.normal_at(v);
        }
        let (lo, hi) = self.bounds();
        let cell = (dist(lo, hi) / 48.0).max(1e-4);
        let mut grid = Grid { min: lo, cell, map: HashMap::new(), of: vec![[i32::MIN; 3]; n] };
        for v in 0..n {
            let k = grid.key(self.pos[v]);
            grid.of[v] = k;
            grid.map.entry(k).or_default().push(v as u32);
        }
        self.grid = grid;
    }

    pub fn bounds(&self) -> (V3, V3) {
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in &self.pos {
            for i in 0..3 {
                lo[i] = lo[i].min(p[i]);
                hi[i] = hi[i].max(p[i]);
            }
        }
        if self.pos.is_empty() { ([0.0; 3], [0.0; 3]) } else { (lo, hi) }
    }

    /// عمودي الوجه موزون بمساحته
    #[inline]
    pub fn face_cross(&self, f: usize) -> V3 {
        let [a, b, c] = self.tris[f].map(|v| self.pos[v as usize]);
        cross(sub(b, a), sub(c, a))
    }

    pub fn normal_at(&self, v: usize) -> V3 {
        let mut n = [0.0; 3];
        for &f in self.faces.get(v) {
            n = add(n, self.face_cross(f as usize));
        }
        norm(n)
    }

    /// بعد تحريك رؤوس: يحدث العموديات والشبكة المكانية للمتأثر فقط، ويرجع كل الرؤوس الي تغيرت
    pub fn moved(&mut self, verts: &[u32]) -> Vec<u32> {
        let mut touched: Vec<u32> = Vec::with_capacity(verts.len() * 2);
        for &v in verts {
            let p = self.pos[v as usize];
            self.grid.update(v as usize, p);
            touched.push(v);
            touched.extend_from_slice(self.near.get(v as usize));
        }
        touched.sort_unstable();
        touched.dedup();
        for &v in &touched {
            self.nor[v as usize] = self.normal_at(v as usize);
        }
        touched
    }

    /// كل الرؤوس داخل كرة
    pub fn within(&self, c: V3, r: f32, out: &mut Vec<u32>) {
        out.clear();
        let lo = self.grid.key(sub(c, [r; 3]));
        let hi = self.grid.key(add(c, [r; 3]));
        let cells: i64 = (0..3).map(|i| (hi[i] - lo[i] + 1) as i64).product();
        let r2 = r * r;
        let mut take = |list: &[u32]| {
            for &v in list {
                let d = sub(self.pos[v as usize], c);
                if dot(d, d) <= r2 {
                    out.push(v);
                }
            }
        };
        if cells > self.grid.map.len() as i64 {
            for list in self.grid.map.values() {
                take(list);
            }
            out.sort_unstable();
            return;
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    if let Some(list) = self.grid.map.get(&[x, y, z]) {
                        take(list);
                    }
                }
            }
        }
    }

    /// أقرب إصابة لشعاع على الأوجه المواجهة له: (النقطة، رقم المثلث)
    pub fn raycast(&self, o: V3, d: V3) -> Option<(V3, usize)> {
        let mut best = f32::MAX;
        let mut face = 0;
        for (f, t) in self.tris.iter().enumerate() {
            let [a, b, c] = t.map(|v| self.pos[v as usize]);
            let e1 = sub(b, a);
            let e2 = sub(c, a);
            let p = cross(d, e2);
            let det = dot(e1, p);
            if det < 1e-12 {
                continue;
            }
            let s = sub(o, a);
            let u = dot(s, p);
            if u < 0.0 || u > det {
                continue;
            }
            let q = cross(s, e1);
            let w = dot(d, q);
            if w < 0.0 || u + w > det {
                continue;
            }
            let h = dot(e2, q) / det;
            if h > 0.0 && h < best {
                best = h;
                face = f;
            }
        }
        (best < f32::MAX).then(|| (add(o, mul(d, best)), face))
    }

    /// حجم موقع (موجب إذا الأوجه لبرّه)
    pub fn volume(&self) -> f32 {
        self.tris.iter().map(|t| {
            let [a, b, c] = t.map(|v| self.pos[v as usize]);
            dot(a, cross(b, c)) / 6.0
        }).sum()
    }

    /// كل حافة مشتركة بين وجهين بالضبط وباتجاهين متعاكسين
    pub fn is_closed(&self) -> bool {
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.tris {
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                *e.entry((a, b)).or_default() += 1;
            }
        }
        e.iter().all(|(&(a, b), &c)| c == 1 && e.get(&(b, a)) == Some(&1))
    }

    /// يلحم الرؤوس الأقرب من d ويشيل المثلثات المنهارة (دمج حسب المسافة)
    pub fn merge_by_distance(&mut self, d: f32) -> usize {
        let cell = d.max(1e-6);
        let key = |p: V3| [0, 1, 2].map(|i| (p[i] / cell).floor() as i32);
        let mut map: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        let mut remap = vec![0u32; self.pos.len()];
        let mut pos = Vec::new();
        let mut mask = Vec::new();
        for (v, &p) in self.pos.iter().enumerate() {
            let k = key(p);
            let mut found = None;
            'search: for x in -1..=1 {
                for y in -1..=1 {
                    for z in -1..=1 {
                        if let Some(l) = map.get(&[k[0] + x, k[1] + y, k[2] + z]) {
                            if let Some(&u) = l.iter().find(|&&u| dist(pos[u as usize], p) <= d) {
                                found = Some(u);
                                break 'search;
                            }
                        }
                    }
                }
            }
            remap[v] = found.unwrap_or_else(|| {
                let u = pos.len() as u32;
                pos.push(p);
                mask.push(self.mask[v]);
                map.entry(k).or_default().push(u);
                u
            });
        }
        let removed = self.pos.len() - pos.len();
        let mut tris = Vec::with_capacity(self.tris.len());
        let mut sets = Vec::with_capacity(self.tris.len());
        for (f, t) in self.tris.iter().enumerate() {
            let t = t.map(|v| remap[v as usize]);
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                tris.push(t);
                sets.push(self.face_set[f]);
            }
        }
        self.hidden.clear();
        self.pos = pos;
        self.mask = mask;
        self.tris = tris;
        self.face_set = sets;
        self.rebuild();
        removed
    }

    /// كرة من مكعب مقسم: مثلثات متقاربة الحجم بلا أقطاب (12·n² مثلث)
    pub fn sphere(n: usize) -> Mesh {
        let mut m = Mesh::cube(n);
        for p in &mut m.pos {
            let q = p.map(|c| (c * std::f32::consts::FRAC_PI_4).tan());
            *p = norm(q);
        }
        m.rebuild();
        m
    }

    /// مكعب من -1 إلى 1 وكل وجه مقسم n×n
    pub fn cube(n: usize) -> Mesh {
        let n = n.max(1) as i32;
        let mut ids: HashMap<[i32; 3], u32> = HashMap::new();
        let mut pos: Vec<V3> = Vec::new();
        let mut tris = Vec::new();
        for axis in 0..3 {
            for side in [-1, 1] {
                let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut at = |i: i32, j: i32| {
                    let mut k = [0; 3];
                    k[axis] = side * n;
                    k[a] = 2 * i - n;
                    k[b] = 2 * j - n;
                    *ids.entry(k).or_insert_with(|| {
                        pos.push(k.map(|c| c as f32 / n as f32));
                        pos.len() as u32 - 1
                    })
                };
                for i in 0..n {
                    for j in 0..n {
                        let q = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
                        let q = if side > 0 { q } else { [q[0], q[3], q[2], q[1]] };
                        tris.push([q[0], q[1], q[2]]);
                        tris.push([q[0], q[2], q[3]]);
                    }
                }
            }
        }
        Mesh::new(pos, tris)
    }
}
