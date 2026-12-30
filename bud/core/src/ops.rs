//! عمليات على المجسم كله أو على منطقة: القناع، مجموعات الأوجه، المرشحات، الارتكاز، والقماش.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::{HashMap, HashSet};

/// إسقاط نقطة على الشاشة بمصفوفة 4×4 (ترتيب الأعمدة مثل OpenGL)
pub fn project(mvp: &[f32; 16], w: f32, h: f32, p: V3) -> Option<[f32; 2]> {
    let c = |r: usize| mvp[r] * p[0] + mvp[4 + r] * p[1] + mvp[8 + r] * p[2] + mvp[12 + r];
    let cw = c(3);
    (cw > 1e-6).then(|| [(c(0) / cw * 0.5 + 0.5) * w, (0.5 - c(1) / cw * 0.5) * h])
}

pub enum Region {
    /// مستطيل (x0, y0, x1, y1)
    Box([f32; 4]),
    /// تحديد حر: نقاط المضلع
    Lasso(Vec<[f32; 2]>),
    /// خط: كل الي على يمينه
    Line([f32; 2], [f32; 2]),
}

impl Region {
    pub fn contains(&self, p: [f32; 2]) -> bool {
        match self {
            Region::Box(b) => p[0] >= b[0].min(b[2]) && p[0] <= b[0].max(b[2]) && p[1] >= b[1].min(b[3]) && p[1] <= b[1].max(b[3]),
            Region::Lasso(pts) => {
                let mut inside = false;
                let mut j = pts.len().wrapping_sub(1);
                for i in 0..pts.len() {
                    let (a, b) = (pts[i], pts[j]);
                    if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                        inside = !inside;
                    }
                    j = i;
                }
                inside
            }
            Region::Line(a, b) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0.0,
        }
    }
}

/// رؤوس داخل منطقة على الشاشة (تخترق المجسم للجهة الثانية مثل بلندر)
pub fn inside_region(m: &Mesh, mvp: &[f32; 16], w: f32, h: f32, r: &Region) -> Vec<u32> {
    (0..m.pos.len()).filter(|&v| project(mvp, w, h, m.pos[v]).is_some_and(|p| r.contains(p))).map(|v| v as u32).collect()
}

pub fn mask_region(m: &mut Mesh, verts: &[u32], value: f32) {
    for &v in verts {
        m.mask[v as usize] = value;
    }
}

#[derive(Clone, Copy)]
pub enum MaskOp { Clear, Invert, Expand, Contract, Smooth }

pub fn mask_op(m: &mut Mesh, op: MaskOp) {
    let old = m.mask.clone();
    for v in 0..m.mask.len() {
        let near = m.near.get(v);
        let around = || near.iter().map(|&u| old[u as usize]);
        m.mask[v] = match op {
            MaskOp::Clear => 0.0,
            MaskOp::Invert => 1.0 - old[v],
            MaskOp::Expand => around().fold(old[v], f32::max),
            MaskOp::Contract => around().fold(old[v], f32::min),
            MaskOp::Smooth => (old[v] + around().sum::<f32>()) / (near.len() + 1) as f32,
        };
    }
}

/// المثلثات الي رؤوسها كلها مقنّعة
fn masked_faces(m: &Mesh) -> Vec<bool> {
    m.tris.iter().map(|t| t.iter().map(|&v| m.mask[v as usize]).sum::<f32>() > 1.5).collect()
}

/// يبني شبكة من مثلثات مختارة
pub fn pick_faces(m: &Mesh, keep: &[bool]) -> Mesh {
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    let mut sets = Vec::new();
    for (f, t) in m.tris.iter().enumerate() {
        if keep[f] {
            tris.push(t.map(|v| *remap.entry(v).or_insert_with(|| {
                pos.push(m.pos[v as usize]);
                pos.len() as u32 - 1
            })));
            sets.push(m.face_set[f]);
        }
    }
    let mut out = Mesh::new(pos, tris);
    out.face_set = sets;
    out
}

/// حواف مفتوحة (تخص وجه واحد بس) باتجاهها
fn open_edges(tris: &[[u32; 3]]) -> Vec<(u32, u32)> {
    let mut set: HashSet<(u32, u32)> = HashSet::new();
    for t in tris {
        for i in 0..3 {
            set.insert((t[i], t[(i + 1) % 3]));
        }
    }
    let mut out: Vec<(u32, u32)> = set.iter().copied().filter(|&(a, b)| !set.contains(&(b, a))).collect();
    out.sort_unstable();
    out
}

/// يعطي سطح مفتوح سماكة: نسخة داخلية وجدران على الحواف (Solidify)
pub fn solidify(m: &Mesh, thickness: f32) -> Mesh {
    let n = m.pos.len() as u32;
    let mut pos = m.pos.clone();
    pos.extend((0..m.pos.len()).map(|v| sub(m.pos[v], mul(m.nor[v], thickness))));
    let mut tris = m.tris.clone();
    tris.extend(m.tris.iter().map(|t| [t[0] + n, t[2] + n, t[1] + n]));
    for (a, b) in open_edges(&m.tris) {
        tris.push([b, a, a + n]);
        tris.push([b, a + n, b + n]);
    }
    Mesh::new(pos, tris)
}

/// استخراج المنطقة المقنّعة كمجسم مستقل بسماكة
pub fn mask_extract(m: &Mesh, thickness: f32) -> Option<Mesh> {
    let keep = masked_faces(m);
    keep.iter().any(|&k| k).then(|| {
        let mut part = pick_faces(m, &keep);
        for v in 0..part.pos.len() {
            part.pos[v] = add(part.pos[v], mul(part.nor[v], thickness));
        }
        part.rebuild();
        solidify(&part, thickness)
    })
}

/// يسد الفتحات بمروحة من مركز كل حلقة
pub fn fill_holes(m: &mut Mesh) -> usize {
    let edges = open_edges(&m.tris);
    let mut next: HashMap<u32, u32> = edges.iter().copied().collect();
    let mut holes = 0;
    for &(start, _) in &edges {
        let mut ring = vec![start];
        let mut at = start;
        while let Some(b) = next.remove(&at) {
            if b == start {
                break;
            }
            ring.push(b);
            at = b;
        }
        if ring.len() < 3 {
            continue;
        }
        let c = mul(ring.iter().fold([0.0; 3], |a, &v| add(a, m.pos[v as usize])), 1.0 / ring.len() as f32);
        let ci = m.pos.len() as u32;
        m.pos.push(c);
        for i in 0..ring.len() {
            m.tris.push([ring[(i + 1) % ring.len()], ring[i], ci]);
            m.face_set.push(0);
        }
        holes += 1;
    }
    if holes > 0 {
        m.rebuild();
    }
    holes
}

/// قص المجسم عند حدود القناع: يرجع (الباقي، المقصوص) وكلاهما مسدود
pub fn mask_slice(m: &Mesh) -> Option<(Mesh, Mesh)> {
    let cut = masked_faces(m);
    if !cut.iter().any(|&k| k) || cut.iter().all(|&k| k) {
        return None;
    }
    let rest: Vec<bool> = cut.iter().map(|k| !k).collect();
    let mut a = pick_faces(m, &rest);
    let mut b = pick_faces(m, &cut);
    fill_holes(&mut a);
    fill_holes(&mut b);
    Some((a, b))
}

/// مجموعة أوجه جديدة من القناع (أو من منطقة شاشة)
pub fn face_set_from(m: &mut Mesh, verts: &[u32]) -> u32 {
    let id = m.face_set.iter().max().copied().unwrap_or(0) + 1;
    let inside: HashSet<u32> = verts.iter().copied().collect();
    for (f, t) in m.tris.iter().enumerate() {
        if t.iter().all(|v| inside.contains(v)) {
            m.face_set[f] = id;
        }
    }
    id
}

/// الأجزاء غير المتصلة
pub fn loose_parts(m: &Mesh) -> Vec<Mesh> {
    let mut part = vec![usize::MAX; m.pos.len()];
    let mut count = 0;
    for start in 0..m.pos.len() {
        if part[start] != usize::MAX {
            continue;
        }
        part[start] = count;
        let mut todo = vec![start];
        while let Some(v) = todo.pop() {
            for &u in m.near.get(v) {
                if part[u as usize] == usize::MAX {
                    part[u as usize] = count;
                    todo.push(u as usize);
                }
            }
        }
        count += 1;
    }
    (0..count).map(|k| pick_faces(m, &m.tris.iter().map(|t| part[t[0] as usize] == k).collect::<Vec<_>>()))
        .filter(|p| !p.tris.is_empty()).collect()
}

#[derive(Clone, Copy)]
pub enum Filter { Smooth, Inflate, Sharpen, Random, Relax, Scale, Sphere, Rotate(usize) }

/// مرشح على كل المجسم (يحترم القناع). القوة موجبة أو سالبة.
pub fn filter(m: &mut Mesh, kind: Filter, amount: f32) -> Vec<u32> {
    let old = m.pos.clone();
    let count = old.len().max(1);
    let center = mul(old.iter().fold([0.0; 3], |a, &p| add(a, p)), 1.0 / count as f32);
    let radius = old.iter().map(|&p| dist(p, center)).sum::<f32>() / count as f32;
    let edge = m.tris.iter().take(512).map(|t| dist(old[t[0] as usize], old[t[1] as usize])).sum::<f32>() / m.tris.len().clamp(1, 512) as f32;
    let mut changed = Vec::new();
    for v in 0..old.len() {
        let k = amount * (1.0 - m.mask[v]);
        if k == 0.0 {
            continue;
        }
        let p = old[v];
        let near = m.near.get(v);
        let avg = if near.is_empty() { p } else {
            mul(near.iter().fold([0.0; 3], |a, &u| add(a, old[u as usize])), 1.0 / near.len() as f32)
        };
        m.pos[v] = match kind {
            Filter::Smooth => lerp(p, avg, k.clamp(0.0, 1.0)),
            Filter::Sharpen => add(p, mul(sub(p, avg), k)),
            Filter::Inflate => add(p, mul(m.nor[v], k * radius * 0.1)),
            Filter::Random => {
                let h = (v as u32).wrapping_mul(2654435761);
                add(p, mul(m.nor[v], ((h >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * k * edge))
            }
            // تسوية التوزيع على السطح بدون تغيير الشكل
            Filter::Relax => {
                let d = sub(avg, p);
                add(p, mul(sub(d, mul(m.nor[v], dot(d, m.nor[v]))), k.clamp(0.0, 1.0)))
            }
            Filter::Scale => add(center, mul(sub(p, center), 1.0 + k)),
            Filter::Sphere => lerp(p, add(center, mul(norm(sub(p, center)), radius)), k.clamp(0.0, 1.0)),
            Filter::Rotate(axis) => {
                let mut a = [0.0; 3];
                a[axis] = 1.0;
                add(center, rotate(sub(p, center), a, k))
            }
        };
        changed.push(v as u32);
    }
    m.moved(&changed)
}

/// تدوير/تكبير/تحريك الأجزاء غير المقنّعة حول نقطة ارتكاز
pub fn transform_about(m: &mut Mesh, pivot: V3, axis: V3, angle: f32, scale: f32, offset: V3) -> Vec<u32> {
    let mut changed = Vec::new();
    let axis = norm(axis);
    for v in 0..m.pos.len() {
        let w = 1.0 - m.mask[v];
        if w <= 0.0 {
            continue;
        }
        let mut q = sub(m.pos[v], pivot);
        if len(axis) > 0.5 && angle != 0.0 {
            q = rotate(q, axis, angle * w);
        }
        q = mul(q, 1.0 + (scale - 1.0) * w);
        m.pos[v] = add(add(pivot, q), mul(offset, w));
        changed.push(v as u32);
    }
    m.moved(&changed)
}

/// مركز الأجزاء غير المقنّعة القريبة من حافة القناع (ارتكاز تلقائي للثني)
pub fn pivot_from_mask(m: &Mesh) -> V3 {
    let mut sum = [0.0; 3];
    let mut n = 0.0;
    for v in 0..m.pos.len() {
        if m.mask[v] > 0.5 && m.near.get(v).iter().any(|&u| m.mask[u as usize] <= 0.5) {
            sum = add(sum, m.pos[v]);
            n += 1.0;
        }
    }
    if n > 0.0 { mul(sum, 1.0 / n) } else { [0.0; 3] }
}

/// قماش موضعي: نحرك الرؤوس بقوة، وبعدين نرجع أطوال الحواف (XPBD مبسط) فتطلع طيات
pub fn cloth(m: &mut Mesh, verts: &[u32], push: impl Fn(u32) -> V3, iterations: usize) -> Vec<u32> {
    let inside: HashSet<u32> = verts.iter().copied().collect();
    let mut edges = Vec::new();
    for &v in verts {
        for &u in m.near.get(v as usize) {
            if !inside.contains(&u) || v < u {
                edges.push((v, u, dist(m.pos[v as usize], m.pos[u as usize])));
            }
        }
    }
    for &v in verts {
        let k = 1.0 - m.mask[v as usize];
        m.pos[v as usize] = add(m.pos[v as usize], mul(push(v), k));
    }
    for _ in 0..iterations {
        for &(a, b, rest) in &edges {
            let wa = 1.0 - m.mask[a as usize];
            let wb = if inside.contains(&b) { 1.0 - m.mask[b as usize] } else { 0.0 };
            let d = sub(m.pos[b as usize], m.pos[a as usize]);
            let l = len(d);
            if l < 1e-9 || wa + wb <= 0.0 {
                continue;
            }
            // القماش يقاوم المط أكثر من الانضغاط، ولهذا ينطوي
            let stiff = if l > rest { 0.9 } else { 0.35 };
            let fix = mul(d, stiff * (l - rest) / (l * (wa + wb)));
            m.pos[a as usize] = add(m.pos[a as usize], mul(fix, wa));
            m.pos[b as usize] = sub(m.pos[b as usize], mul(fix, wb));
        }
    }
    m.moved(verts)
}
