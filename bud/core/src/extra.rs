//! وضع المجسم، تحديد الرأس والحافة، الأوجه الرباعية، إعادة الطوبولوجيا، بناء المضلعات، الدقة المتعددة.
use crate::edit;
use crate::math::*;
use crate::mesh::Mesh;
use crate::ops;

/// تحريك/تدوير/تكبير المجسم كله حول مركزه (بدون ما يتأثر بالقناع)
pub fn transform(m: &mut Mesh, offset: V3, axis: usize, angle: f32, scale: V3) {
    let (lo, hi) = m.bounds();
    let c = mul(add(lo, hi), 0.5);
    let mut a = [0.0; 3];
    a[axis.min(2)] = 1.0;
    for p in &mut m.pos {
        let mut q = sub(*p, c);
        q = [q[0] * scale[0], q[1] * scale[1], q[2] * scale[2]];
        if angle != 0.0 {
            q = rotate(q, a, angle);
        }
        *p = add(add(c, q), offset);
    }
    m.rebuild();
}

/// محاذاة رؤوس لشبكة القياس
pub fn snap_verts(m: &mut Mesh, verts: &[u32], step: f32) {
    for &v in verts {
        m.pos[v as usize] = edit::snap(m.pos[v as usize], step);
    }
    m.moved(verts);
}

/// أقرب رأس من نقطة الإصابة داخل المثلث
pub fn nearest_vertex(m: &Mesh, face: usize, p: V3) -> u32 {
    *m.tris[face].iter().min_by(|&&a, &&b| dist(m.pos[a as usize], p).total_cmp(&dist(m.pos[b as usize], p))).unwrap()
}

/// أقرب حافة من نقطة الإصابة
pub fn nearest_edge(m: &Mesh, face: usize, p: V3) -> (u32, u32) {
    let t = m.tris[face];
    let d = |i: usize| {
        let (a, b) = (m.pos[t[i] as usize], m.pos[t[(i + 1) % 3] as usize]);
        let ab = sub(b, a);
        let k = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-12)).clamp(0.0, 1.0);
        dist(p, add(a, mul(ab, k)))
    };
    let i = (0..3).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap();
    (t[i], t[(i + 1) % 3])
}

/// دمج المثلثات لأوجه رباعية: الأقطار تنخفي بالعرض السلكي والتصدير
pub fn to_quads(m: &mut Mesh, max_angle: f32) -> usize {
    let (quads, _) = edit::quads(m, max_angle);
    m.hidden = quads.iter().map(|q| if q[0] < q[2] { (q[0], q[2]) } else { (q[2], q[0]) }).collect();
    // القطر هو الحافة المشتركة: الرأسين الثاني والرابع
    m.hidden = quads.iter().map(|q| if q[1] < q[3] { (q[1], q[3]) } else { (q[3], q[1]) }).collect();
    quads.len()
}

/// فصل الأوجه المحددة: يرجع (الباقي، المفصول)
pub fn separate(m: &Mesh, faces: &[usize]) -> Option<(Mesh, Mesh)> {
    let mut cut = vec![false; m.tris.len()];
    for &f in faces {
        *cut.get_mut(f)? = true;
    }
    if !cut.iter().any(|&c| c) || cut.iter().all(|&c| c) {
        return None;
    }
    let rest: Vec<bool> = cut.iter().map(|c| !c).collect();
    Some((ops::pick_faces(m, &rest), ops::pick_faces(m, &cut)))
}

/// وجه جديد من 3 أو 4 رؤوس محددة (بالترتيب الي انضغطت بيه)
pub fn add_face(m: &mut Mesh, verts: &[u32]) -> bool {
    if !(3..=4).contains(&verts.len()) || verts.iter().any(|&v| v as usize >= m.pos.len()) {
        return false;
    }
    for k in 2..verts.len() {
        m.tris.push([verts[0], verts[k - 1], verts[k]]);
        m.face_set.push(0);
    }
    m.rebuild();
    true
}

pub fn delete_faces(m: &mut Mesh, faces: &[usize]) -> bool {
    if faces.is_empty() || faces.len() >= m.tris.len() {
        return false;
    }
    let mut keep = vec![true; m.tris.len()];
    for &f in faces {
        if f < keep.len() {
            keep[f] = false;
        }
    }
    let sets = std::mem::take(&mut m.face_set);
    m.face_set = sets.iter().zip(&keep).filter(|x| *x.1).map(|x| *x.0).collect();
    let mut k = keep.iter();
    m.tris.retain(|_| *k.next().unwrap());
    edit::drop_unused(m);
    true
}

/// إعادة طوبولوجيا: نقاط تنحط على سطح المصدر، وكل 4 تصير وجه
#[derive(Default)]
pub struct Retopo {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    corner: Vec<u32>,
}

impl Retopo {
    /// يضيف زاوية. النقطة القريبة من موجودة تلتحم بيها. يرجع true إذا تكون وجه
    pub fn tap(&mut self, p: V3, normal: V3, weld: f32) -> bool {
        let p = add(p, mul(normal, weld * 0.1));
        let v = match self.pos.iter().position(|&q| dist(p, q) < weld) {
            Some(i) => i as u32,
            None => {
                self.pos.push(p);
                self.pos.len() as u32 - 1
            }
        };
        if self.corner.contains(&v) {
            return false;
        }
        self.corner.push(v);
        if self.corner.len() < 4 {
            return false;
        }
        let q: Vec<u32> = self.corner.drain(..).collect();
        let mut q = [q[0], q[1], q[2], q[3]];
        // الاتجاه لازم يوافق عمودي السطح
        let c = cross(sub(self.pos[q[1] as usize], self.pos[q[0] as usize]), sub(self.pos[q[2] as usize], self.pos[q[0] as usize]));
        if dot(c, normal) < 0.0 {
            q.reverse();
        }
        self.tris.push([q[0], q[1], q[2]]);
        self.tris.push([q[0], q[2], q[3]]);
        true
    }
    pub fn mesh(&self) -> Mesh {
        Mesh::new(self.pos.clone(), self.tris.clone())
    }
}

/// إطار محلي لكل رأس (مماس، مماس ثاني، عمودي)
fn frame(m: &Mesh, v: usize) -> [V3; 3] {
    let n = m.nor[v];
    let e = m.near.get(v).first().map_or([1.0, 0.0, 0.0], |&u| sub(m.pos[u as usize], m.pos[v]));
    let t = norm(sub(e, mul(n, dot(e, n))));
    [t, cross(n, t), n]
}

/// دقة متعددة: كل مستوى = تقسيم الي تحته + تفاصيل محفوظة بإطار السطح
#[derive(Default, Clone)]
pub struct Multires {
    /// تفاصيل المستويات الأعلى من الحالي (الأول = المستوى التالي)
    pub up: Vec<Vec<V3>>,
    /// أعداد رؤوس المستويات الأوطى
    pub down: Vec<Mesh>,
}

impl Multires {
    pub fn level(&self) -> usize {
        self.down.len()
    }
    pub fn levels(&self) -> usize {
        self.down.len() + self.up.len() + 1
    }

    /// مستوى أعلى: يا إما نسترجع تفاصيل محفوظة أو نضيف مستوى جديد
    pub fn raise(&mut self, m: &mut Mesh) -> bool {
        if self.up.is_empty() && m.tris.len() > 100_000 {
            return false;
        }
        let mut fine = edit::subdivide(m, true);
        if let Some(d) = self.up.pop() {
            if d.len() == fine.pos.len() {
                let moved: Vec<V3> = (0..fine.pos.len()).map(|v| {
                    let [t, b, n] = frame(&fine, v);
                    add(fine.pos[v], add(add(mul(t, d[v][0]), mul(b, d[v][1])), mul(n, d[v][2])))
                }).collect();
                fine.pos = moved;
                fine.rebuild();
            } else {
                self.up.clear();
            }
        }
        self.down.push(std::mem::replace(m, fine));
        true
    }

    /// مستوى أوطى: الرؤوس الأصلية تاخذ مكانها الجديد، والباقي ينحفظ كتفاصيل
    pub fn lower(&mut self, m: &mut Mesh) -> bool {
        let Some(mut coarse) = self.down.pop() else { return false };
        if edit::subdivide(&coarse, true).tris != m.tris {
            // تغيرت البنية (مثلاً إعادة بناء) فالمستويات القديمة ما تنفع
            self.down.clear();
            self.up.clear();
            return false;
        }
        let n = coarse.pos.len();
        coarse.pos.copy_from_slice(&m.pos[..n]);
        coarse.mask.copy_from_slice(&m.mask[..n]);
        coarse.rebuild();
        let base = edit::subdivide(&coarse, true);
        let d = (0..m.pos.len()).map(|v| {
            let [t, b, nn] = frame(&base, v);
            let diff = sub(m.pos[v], base.pos[v]);
            [dot(diff, t), dot(diff, b), dot(diff, nn)]
        }).collect();
        self.up.push(d);
        *m = coarse;
        true
    }
}

/// تدوير حول نقطة الأصل على محور
pub fn transform_origin(m: &mut Mesh, axis: usize, angle: f32) {
    let (s, c) = angle.sin_cos();
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    for p in &mut m.pos {
        let (x, y) = (p[u], p[v]);
        p[u] = x * c - y * s;
        p[v] = x * s + y * c;
    }
}
