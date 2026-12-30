//! وضع التحرير: تحديد رؤوس/حواف/أوجه، سحب وإدخال وشطف وقطع، والمعدّلات.
use crate::math::*;
use crate::mesh::Mesh;
use crate::ops;
use std::collections::{HashMap, HashSet};

type Edge = (u32, u32);
fn key(a: u32, b: u32) -> Edge { if a < b { (a, b) } else { (b, a) } }

/// كل الحواف ويا الأوجه الي تشترك بيها
fn edge_faces(m: &Mesh) -> HashMap<Edge, Vec<usize>> {
    let mut map: HashMap<Edge, Vec<usize>> = HashMap::new();
    for (f, t) in m.tris.iter().enumerate() {
        for i in 0..3 {
            map.entry(key(t[i], t[(i + 1) % 3])).or_default().push(f);
        }
    }
    map
}

/// رؤوس أوجه محددة
pub fn verts_of(m: &Mesh, faces: &[usize]) -> Vec<u32> {
    let mut v: Vec<u32> = faces.iter().flat_map(|&f| m.tris[f]).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// توسيع تحديد وجه لكل الأوجه المسطحة وياه (زاوية بين العموديات أقل من الحد)
pub fn flat_region(m: &Mesh, start: usize, angle: f32) -> Vec<usize> {
    let edges = edge_faces(m);
    let n0 = norm(m.face_cross(start));
    let limit = angle.cos();
    let mut seen = HashSet::from([start]);
    let mut todo = vec![start];
    while let Some(f) = todo.pop() {
        let t = m.tris[f];
        for i in 0..3 {
            for &g in &edges[&key(t[i], t[(i + 1) % 3])] {
                if dot(norm(m.face_cross(g)), n0) >= limit && seen.insert(g) {
                    todo.push(g);
                }
            }
        }
    }
    let mut out: Vec<usize> = seen.into_iter().collect();
    out.sort_unstable();
    out
}

fn average_normal(m: &Mesh, faces: &[usize]) -> V3 {
    norm(faces.iter().fold([0.0; 3], |a, &f| add(a, m.face_cross(f))))
}

/// سحب منطقة (Extrude): ننسخ رؤوس المحدد ونبني جدران على حدوده
/// `along_normals` كل رأس بعموديه بدل الاتجاه المشترك
pub fn extrude(m: &mut Mesh, faces: &[usize], distance: f32, along_normals: bool) -> Vec<usize> {
    let selected: HashSet<usize> = faces.iter().copied().collect();
    let dir = average_normal(m, faces);
    let mut normals: HashMap<u32, V3> = HashMap::new();
    for &f in faces {
        let n = m.face_cross(f);
        for v in m.tris[f] {
            let e = normals.entry(v).or_insert([0.0; 3]);
            *e = add(*e, n);
        }
    }
    let mut inside: HashSet<(u32, u32)> = HashSet::new();
    for &f in faces {
        let t = m.tris[f];
        for i in 0..3 {
            inside.insert((t[i], t[(i + 1) % 3]));
        }
    }
    let mut border: Vec<(u32, u32)> = inside.iter().copied().filter(|&(a, b)| !inside.contains(&(b, a))).collect();
    border.sort_unstable();
    let mut copy: HashMap<u32, u32> = HashMap::new();
    for v in verts_of(m, faces) {
        let d = if along_normals { norm(normals[&v]) } else { dir };
        copy.insert(v, m.pos.len() as u32);
        m.pos.push(add(m.pos[v as usize], mul(d, distance)));
        m.mask.push(m.mask[v as usize]);
    }
    for &f in &selected {
        m.tris[f] = m.tris[f].map(|v| copy[&v]);
    }
    for (a, b) in border {
        let (a2, b2) = (copy[&a], copy[&b]);
        for t in [[a, b, b2], [a, b2, a2]] {
            m.tris.push(t);
            m.face_set.push(0);
        }
    }
    m.rebuild();
    faces.to_vec()
}

/// حدود داخلية (Inset): سحب بمسافة صفر وبعدين تصغير نحو المركز
pub fn inset(m: &mut Mesh, faces: &[usize], amount: f32) {
    let old = m.pos.len();
    extrude(m, faces, 0.0, false);
    let n = m.pos.len() - old;
    if n == 0 {
        return;
    }
    let c = mul(m.pos[old..].iter().fold([0.0; 3], |a, &p| add(a, p)), 1.0 / n as f32);
    for p in &mut m.pos[old..] {
        *p = lerp(*p, c, amount.clamp(0.0, 0.95));
    }
    m.rebuild();
}

/// قطع بمستوى: كل مثلث يقطعه المستوى ينقسم، ويا `clear` ينحذف الجانب الموجب وينسد
pub fn bisect(m: &mut Mesh, point: V3, normal: V3, clear: bool) {
    let n = norm(normal);
    let side: Vec<f32> = m.pos.iter().map(|&p| {
        let d = dot(sub(p, point), n);
        if d.abs() < 1e-5 { 0.0 } else { d }
    }).collect();
    let mut cuts: HashMap<Edge, u32> = HashMap::new();
    let mut tris = Vec::new();
    let mut sets = Vec::new();
    for (f, t) in m.tris.clone().into_iter().enumerate() {
        // نمشي على محيط المثلث ونفصل النقاط للجهتين
        let (mut pos, mut neg) = (Vec::new(), Vec::new());
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let (da, db) = (side[a as usize], side[b as usize]);
            if da >= 0.0 { pos.push(a); }
            if da <= 0.0 { neg.push(a); }
            if da * db < 0.0 {
                let v = *cuts.entry(key(a, b)).or_insert_with(|| {
                    let (x, y) = key(a, b);
                    let (dx, dy) = (side[x as usize], side[y as usize]);
                    let p = lerp(m.pos[x as usize], m.pos[y as usize], dx / (dx - dy));
                    m.pos.push(p);
                    m.mask.push(m.mask[x as usize]);
                    m.pos.len() as u32 - 1
                });
                pos.push(v);
                neg.push(v);
            }
        }
        let on_plane = t.iter().all(|&v| side[v as usize] == 0.0);
        for (poly, is_pos) in [(&pos, true), (&neg, false)] {
            if (clear && is_pos) || (on_plane && is_pos) {
                continue;
            }
            for k in 2..poly.len() {
                tris.push([poly[0], poly[k - 1], poly[k]]);
                sets.push(m.face_set[f]);
            }
        }
    }
    m.tris = tris;
    m.face_set = sets;
    drop_unused(m);
    if clear {
        ops::fill_holes(m);
    }
}

pub fn drop_unused(m: &mut Mesh) {
    let mut remap = vec![u32::MAX; m.pos.len()];
    let mut pos = Vec::new();
    let mut mask = Vec::new();
    for t in &mut m.tris {
        for v in t.iter_mut() {
            let i = *v as usize;
            if remap[i] == u32::MAX {
                remap[i] = pos.len() as u32;
                pos.push(m.pos[i]);
                mask.push(m.mask.get(i).copied().unwrap_or(0.0));
            }
            *v = remap[i];
        }
    }
    // الأقطار المخفية تتبع الترقيم الجديد
    m.hidden = m.hidden.iter().filter_map(|&(a, b)| {
        let (a, b) = (remap[a as usize], remap[b as usize]);
        (a != u32::MAX && b != u32::MAX).then(|| (a.min(b), a.max(b)))
    }).collect();
    m.pos = pos;
    m.mask = mask;
    m.rebuild();
}

/// حلقة قطع: مستوى عمودي على الحافة المختارة يمر بنسبة t منها
pub fn loop_cut(m: &mut Mesh, a: u32, b: u32, t: f32) {
    let (p, q) = (m.pos[a as usize], m.pos[b as usize]);
    bisect(m, lerp(p, q, t.clamp(0.05, 0.95)), sub(q, p), false);
}

/// شطف: كل حافة زاويتها أحد من الحد تنقص (نقطع الزاوية بمستوى)
pub fn bevel(m: &mut Mesh, width: f32, sharp_angle: f32) -> usize {
    let limit = sharp_angle.cos();
    let mut planes: Vec<(V3, V3)> = Vec::new();
    for (e, f) in edge_faces(m) {
        if f.len() != 2 {
            continue;
        }
        let (n1, n2) = (norm(m.face_cross(f[0])), norm(m.face_cross(f[1])));
        if dot(n1, n2) > limit {
            continue;
        }
        // بس الحواف المحدبة
        let other = *m.tris[f[1]].iter().find(|&&v| v != e.0 && v != e.1).unwrap_or(&e.0);
        if dot(n1, sub(m.pos[other as usize], m.pos[e.0 as usize])) >= 0.0 {
            continue;
        }
        let n = norm(add(n1, n2));
        let p = sub(m.pos[e.0 as usize], mul(n, width));
        if !planes.iter().any(|&(q, k)| dot(k, n) > 0.999 && dot(sub(p, q), n).abs() < 1e-3) {
            planes.push((p, n));
        }
    }
    planes.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    for &(p, n) in &planes {
        bisect(m, p, n, true);
        m.merge_by_distance(width * 0.02);
    }
    planes.len()
}

/// دمج مثلثين متجاورين بوجه رباعي (يختار أقرب شكل للمستطيل)
pub fn quads(m: &Mesh, max_angle: f32) -> (Vec<[u32; 4]>, Vec<[u32; 3]>) {
    let limit = max_angle.cos();
    let mut pairs: Vec<(f32, usize, usize, [u32; 4])> = Vec::new();
    for ((a, b), f) in edge_faces(m) {
        if f.len() != 2 || dot(norm(m.face_cross(f[0])), norm(m.face_cross(f[1]))) < limit {
            continue;
        }
        let t = m.tris[f[0]];
        let Some(i) = (0..3).find(|&i| key(t[i], t[(i + 1) % 3]) == (a, b)) else { continue };
        let c = t[(i + 2) % 3];
        let Some(&d) = m.tris[f[1]].iter().find(|&&v| v != a && v != b) else { continue };
        let q = [c, t[i], d, t[(i + 1) % 3]];
        let p = q.map(|v| m.pos[v as usize]);
        // كلما الزوايا أقرب لـ90 أحسن
        let score: f32 = (0..4).map(|k| dot(norm(sub(p[(k + 1) % 4], p[k])), norm(sub(p[(k + 3) % 4], p[k]))).abs()).sum();
        if score < 2.4 {
            pairs.push((score, f[0], f[1], q));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let mut used = vec![false; m.tris.len()];
    let mut out = Vec::new();
    for (_, f, g, q) in pairs {
        if !used[f] && !used[g] {
            used[f] = true;
            used[g] = true;
            out.push(q);
        }
    }
    let left = (0..m.tris.len()).filter(|&f| !used[f]).map(|f| m.tris[f]).collect();
    (out, left)
}

/// تحرير متناسب: نحرك رؤوس محددة والجوار يتبعها بتأثير متدرج
pub fn move_proportional(m: &mut Mesh, verts: &[u32], delta: V3, radius: f32) -> Vec<u32> {
    let centers: Vec<V3> = verts.iter().map(|&v| m.pos[v as usize]).collect();
    let mut weight: HashMap<u32, f32> = verts.iter().map(|&v| (v, 1.0)).collect();
    if radius > 0.0 {
        let mut near = Vec::new();
        for &c in &centers {
            m.within(c, radius, &mut near);
            for &u in &near {
                let w = crate::brush::falloff(crate::brush::Falloff::Smooth, dist(m.pos[u as usize], c) / radius);
                let e = weight.entry(u).or_insert(0.0);
                *e = e.max(w);
            }
        }
    }
    for (&v, &w) in &weight {
        m.pos[v as usize] = add(m.pos[v as usize], mul(delta, w * (1.0 - m.mask[v as usize])));
    }
    let mut ids: Vec<u32> = weight.into_keys().collect();
    ids.sort_unstable();
    m.moved(&ids)
}

/// محاذاة لشبكة القياس
pub fn snap(p: V3, step: f32) -> V3 {
    if step > 0.0 { p.map(|c| (c / step).round() * step) } else { p }
}

/// ثني حول محور: الزاوية تزيد على طول المجسم (بالمحور `along`)
pub fn bend(m: &mut Mesh, along: usize, around: usize, angle: f32) {
    let (lo, hi) = m.bounds();
    let size = hi[along] - lo[along];
    if size < 1e-6 || angle.abs() < 1e-4 {
        return;
    }
    let other = 3 - along - around;
    let mid = (lo[along] + hi[along]) * 0.5;
    let r = size / angle;
    for p in &mut m.pos {
        let a = (p[along] - mid) / r;
        let d = r - p[other];
        p[along] = mid + d * a.sin();
        p[other] = r - d * a.cos();
    }
    m.rebuild();
}

/// لف: الدوران يزيد على طول المحور (Warp/Twist)
pub fn twist(m: &mut Mesh, axis: usize, angle: f32) {
    let (lo, hi) = m.bounds();
    let size = (hi[axis] - lo[axis]).max(1e-6);
    let mut a = [0.0; 3];
    a[axis] = 1.0;
    for p in &mut m.pos {
        *p = rotate(*p, a, angle * ((p[axis] - lo[axis]) / size - 0.5));
    }
    m.rebuild();
}

/// معدّل المرآة: نعكس على محور ونلحم الخط الوسطي
pub fn mirror(m: &Mesh, axis: usize) -> Mesh {
    let mut half = m.clone();
    let mut n = [0.0; 3];
    n[axis] = -1.0;
    bisect_open(&mut half, n);
    let off = half.pos.len() as u32;
    let mut pos = half.pos.clone();
    pos.extend(half.pos.iter().map(|&p| {
        let mut q = p;
        q[axis] = -q[axis];
        q
    }));
    let mut tris = half.tris.clone();
    tris.extend(half.tris.iter().map(|t| [t[0] + off, t[2] + off, t[1] + off]));
    let mut out = Mesh::new(pos, tris);
    out.merge_by_distance(1e-4);
    out
}

/// يخلي الجانب الموجب بس (بدون سد) استعداداً للمرآة
fn bisect_open(m: &mut Mesh, normal: V3) {
    bisect(m, [0.0; 3], normal, false);
    let keep: Vec<bool> = m.tris.iter().map(|t| t.iter().map(|&v| dot(m.pos[v as usize], normal)).sum::<f32>() < 1e-6).collect();
    *m = ops::pick_faces(m, &keep);
}

/// معدّل المصفوفة: نسخ بعدد ومسافة
pub fn array(m: &Mesh, count: usize, step: V3) -> Mesh {
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    for k in 0..count.clamp(1, 32) {
        let off = pos.len() as u32;
        pos.extend(m.pos.iter().map(|&p| add(p, mul(step, k as f32))));
        tris.extend(m.tris.iter().map(|t| t.map(|v| v + off)));
    }
    Mesh::new(pos, tris)
}

/// تقسيم (Loop subdivision): كل مثلث ← أربعة. `smooth` ينعم الشكل
pub fn subdivide(m: &Mesh, smooth: bool) -> Mesh {
    let edges = edge_faces(m);
    let mut mid: HashMap<Edge, u32> = HashMap::new();
    let mut pos = m.pos.clone();
    let mut mask = m.mask.clone();
    if smooth {
        for v in 0..m.pos.len() {
            let near = m.near.get(v);
            let n = near.len();
            if n < 3 || near.iter().any(|&u| edges[&key(v as u32, u)].len() != 2) {
                continue;
            }
            let b = if n == 3 { 3.0 / 16.0 } else { 3.0 / (8.0 * n as f32) };
            let sum = near.iter().fold([0.0; 3], |a, &u| add(a, m.pos[u as usize]));
            pos[v] = add(mul(m.pos[v], 1.0 - n as f32 * b), mul(sum, b));
        }
    }
    let mut tris = Vec::with_capacity(m.tris.len() * 4);
    let mut sets = Vec::with_capacity(m.tris.len() * 4);
    for (f, t) in m.tris.iter().enumerate() {
        let mut e = [0u32; 3];
        for i in 0..3 {
            let k = key(t[i], t[(i + 1) % 3]);
            e[i] = *mid.entry(k).or_insert_with(|| {
                let (a, b) = (m.pos[k.0 as usize], m.pos[k.1 as usize]);
                let around = &edges[&k];
                let p = if smooth && around.len() == 2 {
                    let wing = around.iter().map(|&g| {
                        let &w = m.tris[g].iter().find(|&&v| v != k.0 && v != k.1).unwrap_or(&k.0);
                        m.pos[w as usize]
                    }).fold([0.0; 3], add);
                    add(mul(add(a, b), 0.375), mul(wing, 0.125))
                } else {
                    lerp(a, b, 0.5)
                };
                pos.push(p);
                mask.push((m.mask[k.0 as usize] + m.mask[k.1 as usize]) * 0.5);
                pos.len() as u32 - 1
            });
        }
        tris.extend([[t[0], e[0], e[2]], [t[1], e[1], e[0]], [t[2], e[2], e[1]], [e[0], e[1], e[2]]]);
        sets.extend([m.face_set[f]; 4]);
    }
    let mut out = Mesh::new(pos, tris);
    out.mask = mask;
    out.face_set = sets;
    out
}

/// هل نكدر نطوي الحافة بدون ما نخرب الشبكة؟
fn can_collapse(m: &Mesh, a: u32, b: u32, to: V3, faces: &[Vec<usize>], tris: &[[u32; 3]], dead: &[bool]) -> bool {
    let ring = |v: u32| -> HashSet<u32> {
        faces[v as usize].iter().filter(|&&f| !dead[f]).flat_map(|&f| tris[f]).filter(|&u| u != v).collect()
    };
    // لازم بالضبط جارين مشتركين، وإلا يتكون انثناء غير صالح
    if ring(a).intersection(&ring(b)).count() != 2 {
        return false;
    }
    for v in [a, b] {
        for &f in &faces[v as usize] {
            let t = tris[f];
            if dead[f] || (t.contains(&a) && t.contains(&b)) {
                continue;
            }
            let p = t.map(|u| m.pos[u as usize]);
            let q = t.map(|u| if u == a || u == b { to } else { m.pos[u as usize] });
            let n1 = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let n2 = cross(sub(q[1], q[0]), sub(q[2], q[0]));
            if dot(norm(n1), norm(n2)) < 0.2 {
                return false;
            }
        }
    }
    true
}

/// يطوي الحواف الأقصر من `shorter` لحد ما يوصل لعدد المثلثات المطلوب
pub fn collapse(m: &mut Mesh, target: usize, shorter: f32, only: Option<&dyn Fn(V3) -> bool>) {
    for _ in 0..24 {
        let live = m.tris.len();
        if live <= target {
            break;
        }
        let mut order: Vec<(f32, u32, u32)> = edge_faces(m).into_iter()
            .filter(|(e, f)| f.len() == 2 && only.is_none_or(|o| o(lerp(m.pos[e.0 as usize], m.pos[e.1 as usize], 0.5))))
            .map(|(e, _)| (dist(m.pos[e.0 as usize], m.pos[e.1 as usize]), e.0, e.1))
            .filter(|x| x.0 < shorter).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        let mut faces: Vec<Vec<usize>> = (0..m.pos.len()).map(|v| m.faces.get(v).iter().map(|&f| f as usize).collect()).collect();
        let mut tris = m.tris.clone();
        let mut dead = vec![false; tris.len()];
        let mut locked = vec![false; m.pos.len()];
        let mut count = live;
        for (_, a, b) in order {
            if count <= target {
                break;
            }
            if locked[a as usize] || locked[b as usize] {
                continue;
            }
            let to = lerp(m.pos[a as usize], m.pos[b as usize], 0.5);
            if !can_collapse(m, a, b, to, &faces, &tris, &dead) {
                continue;
            }
            m.pos[a as usize] = to;
            for f in faces[b as usize].clone() {
                if dead[f] {
                    continue;
                }
                if tris[f].contains(&a) {
                    dead[f] = true;
                    count -= 1;
                } else {
                    tris[f] = tris[f].map(|v| if v == b { a } else { v });
                    faces[a as usize].push(f);
                }
            }
            for &f in &faces[a as usize] {
                for v in tris[f] {
                    locked[v as usize] = true;
                }
            }
        }
        if count == live {
            break;
        }
        let sets = m.face_set.clone();
        m.tris = tris.iter().zip(&dead).filter(|(_, &d)| !d).map(|(t, _)| *t).collect();
        m.face_set = sets.iter().zip(&dead).filter(|(_, &d)| !d).map(|(s, _)| *s).collect();
        drop_unused(m);
    }
}

/// تقليل المضلعات لنسبة من العدد الحالي
pub fn decimate(m: &mut Mesh, ratio: f32) {
    let target = (m.tris.len() as f32 * ratio.clamp(0.02, 1.0)) as usize;
    collapse(m, target.max(4), f32::MAX, None);
}

/// تفاصيل ديناميكية: داخل الكرة نقسم الحواف الأطول من `detail` ونطوي الأقصر من نصفه
pub fn dyntopo(m: &mut Mesh, center: V3, radius: f32, detail: f32) {
    let near = |p: V3| dist(p, center) <= radius * 1.2;
    for _ in 0..2 {
        let edges = edge_faces(m);
        let mut long: Vec<(f32, Edge)> = edges.iter()
            .filter(|(e, _)| near(lerp(m.pos[e.0 as usize], m.pos[e.1 as usize], 0.5)))
            .map(|(e, _)| (dist(m.pos[e.0 as usize], m.pos[e.1 as usize]), *e))
            .filter(|x| x.0 > detail).collect();
        if long.is_empty() {
            break;
        }
        long.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut busy = vec![false; m.tris.len()];
        for (_, e) in long {
            let around = edges[&e].clone();
            if around.iter().any(|&f| busy[f]) {
                continue;
            }
            let v = m.pos.len() as u32;
            m.pos.push(lerp(m.pos[e.0 as usize], m.pos[e.1 as usize], 0.5));
            m.mask.push((m.mask[e.0 as usize] + m.mask[e.1 as usize]) * 0.5);
            for f in around {
                busy[f] = true;
                let t = m.tris[f];
                let Some(i) = (0..3).find(|&i| key(t[i], t[(i + 1) % 3]) == e) else { continue };
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                m.tris[f] = [a, v, c];
                m.tris.push([v, b, c]);
                m.face_set.push(m.face_set[f]);
                busy.push(true);
            }
        }
        m.rebuild();
    }
    collapse(m, 4, detail * 0.4, Some(&near));
}

/// عموديات موزونة بزاوية الوجه عند الرأس (تظليل أنظف)
pub fn weighted_normals(m: &mut Mesh) {
    let mut n = vec![[0.0f32; 3]; m.pos.len()];
    for t in &m.tris {
        let p = t.map(|v| m.pos[v as usize]);
        let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        for i in 0..3 {
            let a = norm(sub(p[(i + 1) % 3], p[i]));
            let b = norm(sub(p[(i + 2) % 3], p[i]));
            let w = dot(a, b).clamp(-1.0, 1.0).acos();
            n[t[i] as usize] = add(n[t[i] as usize], mul(face, w));
        }
    }
    m.nor = n.into_iter().map(norm).collect();
}
