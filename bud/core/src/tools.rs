//! أدوات الشبكة: العموديات، جسر الحلقات، السكين، الدمج والإذابة، انزلاق الحواف، اللف على سطح، القفص.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::{HashMap, HashSet};

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

pub fn volume(m: &Mesh) -> f32 {
    m.tris.iter().map(|t| {
        let [a, b, c] = t.map(|v| m.pos[v as usize]);
        dot(a, cross(b, c))
    }).sum::<f32>() / 6.0
}

/// قلب اتجاه الأوجه المحددة (أو الكل)
pub fn flip(m: &mut Mesh, faces: &[usize]) {
    let all: Vec<usize> = if faces.is_empty() { (0..m.tris.len()).collect() } else { faces.to_vec() };
    for f in all {
        if let Some(t) = m.tris.get_mut(f) {
            t.swap(1, 2);
        }
    }
    m.rebuild();
}

/// يوحد اتجاه كل قطعة متصلة ويخليها لبرّه. يرجع عدد الأوجه الي انقلبت
pub fn recalculate(m: &mut Mesh) -> usize {
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (f, t) in m.tris.iter().enumerate() {
        for i in 0..3 {
            edges.entry(key(t[i], t[(i + 1) % 3])).or_default().push(f);
        }
    }
    let directed = |t: [u32; 3], a: u32, b: u32| (0..3).any(|i| t[i] == a && t[(i + 1) % 3] == b);
    let mut seen = vec![false; m.tris.len()];
    let mut flipped = 0;
    for start in 0..m.tris.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut part = vec![start];
        let mut at = 0;
        let mut turned = HashSet::new();
        while at < part.len() {
            let f = part[at];
            at += 1;
            let t = m.tris[f];
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                for &g in &edges[&key(a, b)] {
                    if !seen[g] {
                        seen[g] = true;
                        // الجار الصحيح يمشي الحافة المشتركة بالعكس
                        if directed(m.tris[g], a, b) {
                            m.tris[g].swap(1, 2);
                            turned.insert(g);
                        }
                        part.push(g);
                    }
                }
            }
        }
        let vol: f32 = part.iter().map(|&f| {
            let [a, b, c] = m.tris[f].map(|v| m.pos[v as usize]);
            dot(a, cross(b, c))
        }).sum();
        if vol < 0.0 {
            for &f in &part {
                m.tris[f].swap(1, 2);
                if !turned.remove(&f) {
                    turned.insert(f);
                }
            }
        }
        flipped += turned.len();
    }
    m.rebuild();
    flipped
}

/// حلقات الحافة المفتوحة، كل حلقة مرتبة حسب اتجاه الأوجه
pub fn boundary_loops(m: &Mesh) -> Vec<Vec<u32>> {
    let mut has = HashSet::new();
    for t in &m.tris {
        for i in 0..3 {
            has.insert((t[i], t[(i + 1) % 3]));
        }
    }
    let mut next: HashMap<u32, u32> = has.iter().filter(|(a, b)| !has.contains(&(*b, *a))).copied().collect();
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    let mut out = Vec::new();
    for s in starts {
        let mut ring = Vec::new();
        let mut at = s;
        while let Some(n) = next.remove(&at) {
            ring.push(at);
            at = n;
        }
        if ring.len() > 2 && at == s {
            out.push(ring);
        }
    }
    out
}

/// يوصل حلقتين مفتوحتين بشريط أوجه
pub fn bridge(m: &mut Mesh, a: &[u32], b: &[u32]) {
    // الحلقة الثانية تنمشي بالعكس، ونبدي من أقرب رأسين
    let b: Vec<u32> = b.iter().rev().copied().collect();
    let p = |v: u32| m.pos[v as usize];
    let start = (0..b.len()).min_by(|&i, &j| dist(p(a[0]), p(b[i])).total_cmp(&dist(p(a[0]), p(b[j])))).unwrap_or(0);
    let b: Vec<u32> = (0..b.len()).map(|i| b[(start + i) % b.len()]).collect();
    let (mut i, mut j) = (0, 0);
    let mut new = Vec::new();
    while i < a.len() || j < b.len() {
        let (x, y) = (a[i % a.len()], b[j % b.len()]);
        if j >= b.len() || (i < a.len() && (i + 1) * b.len() <= (j + 1) * a.len()) {
            new.push([a[(i + 1) % a.len()], x, y]);
            i += 1;
        } else {
            new.push([y, b[(j + 1) % b.len()], x]);
            j += 1;
        }
    }
    m.tris.extend(new);
    m.rebuild();
}

/// يدمج الرؤوس بنقطة وحدة (مركزها)، ويشيل المثلثات المنطوية
pub fn merge_verts(m: &mut Mesh, verts: &[u32]) -> bool {
    if verts.len() < 2 {
        return false;
    }
    let keep = verts[0];
    let mut c = [0.0; 3];
    for &v in verts {
        c = add(c, m.pos[v as usize]);
    }
    m.pos[keep as usize] = mul(c, 1.0 / verts.len() as f32);
    let set: HashSet<u32> = verts.iter().copied().collect();
    let mut sets = Vec::new();
    let mut tris = Vec::new();
    for (f, t) in m.tris.iter().enumerate() {
        let t = t.map(|v| if set.contains(&v) { keep } else { v });
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            tris.push(t);
            sets.push(m.face_set[f]);
        }
    }
    if tris.is_empty() {
        return false;
    }
    m.tris = tris;
    m.face_set = sets;
    crate::edit::drop_unused(m);
    m.rebuild();
    true
}

/// إذابة: كل رأس ينطوي على أقرب جار، فيختفي بدون ما ينفتح ثقب
pub fn dissolve(m: &mut Mesh, verts: &[u32]) -> bool {
    let mut positions: Vec<V3> = verts.iter().map(|&v| m.pos[v as usize]).collect();
    let mut done = false;
    while let Some(p) = positions.pop() {
        let Some(v) = (0..m.pos.len()).find(|&i| dist(m.pos[i], p) < 1e-7) else { continue };
        let near = m.near.get(v).iter().copied().min_by(|&a, &b| dist(m.pos[a as usize], p).total_cmp(&dist(m.pos[b as usize], p)));
        let Some(n) = near else { continue };
        let target = m.pos[n as usize];
        if merge_verts(m, &[n, v as u32]) {
            // الجار يبقى بمكانه، مو بالنص
            if let Some(i) = (0..m.pos.len()).find(|&i| dist(m.pos[i], mul(add(target, p), 0.5)) < 1e-6) {
                m.pos[i] = target;
            }
            m.rebuild();
            done = true;
        }
    }
    done
}

/// انزلاق: كل رأس محدد يتحرك على حافته باتجاه الجار غير المحدد. t بين -1 و 1
pub fn slide(m: &mut Mesh, verts: &[u32], t: f32) -> bool {
    let set: HashSet<u32> = verts.iter().copied().collect();
    let mut side: V3 = [0.0; 3];
    let mut moves = Vec::new();
    for &v in verts {
        let p = m.pos[v as usize];
        let out: Vec<V3> = m.near.get(v as usize).iter().filter(|u| !set.contains(u)).map(|&u| sub(m.pos[u as usize], p)).collect();
        if out.is_empty() {
            continue;
        }
        if len(side) < 1e-6 {
            side = norm(out[0]);
        }
        let want = if t >= 0.0 { side } else { mul(side, -1.0) };
        let best = out.iter().copied().max_by(|a, b| dot(norm(*a), want).total_cmp(&dot(norm(*b), want))).unwrap_or(out[0]);
        moves.push((v, add(p, mul(best, t.abs().min(0.95)))));
    }
    for &(v, p) in &moves {
        m.pos[v as usize] = p;
    }
    m.rebuild();
    !moves.is_empty()
}

/// سكين: يقطع المثلثات الي يقطعها المستوي بين نقطتين (بس بطول القطعة)
pub fn knife(m: &mut Mesh, a: V3, b: V3, normal: V3) -> usize {
    let dir = sub(b, a);
    let l2 = dot(dir, dir);
    let n = cross(dir, normal);
    if l2 < 1e-10 || len(n) < 1e-8 {
        return 0;
    }
    let n = norm(n);
    let reach = l2.sqrt() * 0.6;
    let side = |p: V3| dot(sub(p, a), n);
    let along = |p: V3| dot(sub(p, a), dir) / l2;
    let mut cut: HashMap<(u32, u32), u32> = HashMap::new();
    let count = m.tris.len();
    for f in 0..count {
        let t = m.tris[f];
        for i in 0..3 {
            let (u, v) = (t[i], t[(i + 1) % 3]);
            let (su, sv) = (side(m.pos[u as usize]), side(m.pos[v as usize]));
            if su * sv >= 0.0 || su.abs() < 1e-6 || sv.abs() < 1e-6 || cut.contains_key(&key(u, v)) {
                continue;
            }
            let p = lerp(m.pos[u as usize], m.pos[v as usize], su / (su - sv));
            let s = along(p);
            let off = dot(sub(p, add(a, mul(dir, s))), norm(normal)).abs();
            if !(-0.02..=1.02).contains(&s) || off > reach {
                continue;
            }
            cut.insert(key(u, v), m.pos.len() as u32);
            m.pos.push(p);
            m.mask.push(0.0);
            if m.paint.colors.len() == m.pos.len() - 1 {
                let c = lerp(m.paint.colors[u as usize], m.paint.colors[v as usize], su / (su - sv));
                m.paint.colors.push(c);
            }
        }
    }
    if cut.is_empty() {
        return 0;
    }
    let mut tris = Vec::new();
    let mut sets = Vec::new();
    for (f, t) in m.tris.iter().enumerate() {
        let mid: Vec<Option<u32>> = (0..3).map(|i| cut.get(&key(t[i], t[(i + 1) % 3])).copied()).collect();
        let hits = mid.iter().flatten().count();
        let new: Vec<[u32; 3]> = match hits {
            0 => vec![*t],
            1 => {
                let i = mid.iter().position(Option::is_some).unwrap_or(0);
                let (a, b, c, x) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3], mid[i].unwrap_or(0));
                vec![[a, x, c], [x, b, c]]
            }
            2 => {
                // نبدي من الحافة غير المقطوعة
                let i = mid.iter().position(Option::is_none).unwrap_or(0);
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let (x, y) = (mid[(i + 1) % 3].unwrap_or(0), mid[(i + 2) % 3].unwrap_or(0));
                vec![[a, b, x], [a, x, y], [y, x, c]]
            }
            _ => {
                let (x, y, z) = (mid[0].unwrap_or(0), mid[1].unwrap_or(0), mid[2].unwrap_or(0));
                vec![[t[0], x, z], [x, t[1], y], [z, y, t[2]], [x, y, z]]
            }
        };
        sets.extend(std::iter::repeat_n(m.face_set[f], new.len()));
        tris.extend(new);
    }
    m.tris = tris;
    m.face_set = sets;
    m.rebuild();
    cut.len()
}

/// أقرب نقطة على مثلث
pub fn closest_on_triangle(p: V3, a: V3, b: V3, c: V3) -> V3 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add(a, mul(ab, d1 / (d1 - d3)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add(a, mul(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add(b, mul(sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let k = 1.0 / (va + vb + vc);
    add(a, add(mul(ab, vb * k), mul(ac, vc * k)))
}

/// أقرب نقطة على سطح المجسم (المثلث وعموديه)
pub fn closest_on_mesh(m: &Mesh, p: V3, near: &mut Vec<u32>) -> Option<(V3, V3)> {
    let (lo, hi) = m.bounds();
    let size = dist(lo, hi).max(1e-4);
    let mut r = size / 40.0;
    loop {
        m.within(p, r, near);
        if !near.is_empty() || r > size * 16.0 {
            break;
        }
        r *= 2.0;
    }
    // نوسع شوية لأن أقرب سطح ممكن مو عند أقرب رأس
    let first = near.iter().map(|&v| dist(m.pos[v as usize], p)).fold(f32::MAX, f32::min);
    m.within(p, first * 1.6 + size / 40.0, near);
    let mut best: Option<(f32, V3, V3)> = None;
    for &v in near.iter() {
        for &f in m.faces.get(v as usize) {
            let [a, b, c] = m.tris[f as usize].map(|v| m.pos[v as usize]);
            let q = closest_on_triangle(p, a, b, c);
            let d = dist(q, p);
            if best.is_none_or(|x| d < x.0) {
                best = Some((d, q, norm(cross(sub(b, a), sub(c, a)))));
            }
        }
    }
    best.map(|x| (x.1, x.2))
}

/// يلف المجسم على سطح ثاني بمسافة ثابتة (للملابس والتفاصيل). القناع يحمي
pub fn shrinkwrap(m: &mut Mesh, target: &Mesh, offset: f32) {
    let mut near = Vec::new();
    for v in 0..m.pos.len() {
        let free = 1.0 - m.mask[v];
        if free <= 0.0 {
            continue;
        }
        if let Some((q, n)) = closest_on_mesh(target, m.pos[v], &mut near) {
            m.pos[v] = lerp(m.pos[v], add(q, mul(n, offset)), free);
        }
    }
    m.rebuild();
}

/// قفص 3×3×3: تحريك نقطة تحكم يشوه المجسم كله بنعومة
pub fn lattice(m: &mut Mesh, point: [usize; 3], delta: V3) {
    let (lo, hi) = m.bounds();
    let bern = |i: usize, t: f32| match i {
        0 => (1.0 - t) * (1.0 - t),
        1 => 2.0 * t * (1.0 - t),
        _ => t * t,
    };
    for v in 0..m.pos.len() {
        let p = m.pos[v];
        let mut w = 1.0 - m.mask[v];
        for k in 0..3 {
            let t = if hi[k] - lo[k] > 1e-6 { (p[k] - lo[k]) / (hi[k] - lo[k]) } else { 0.5 };
            w *= bern(point[k].min(2), t.clamp(0.0, 1.0));
        }
        m.pos[v] = add(p, mul(delta, w));
    }
    m.rebuild();
}
