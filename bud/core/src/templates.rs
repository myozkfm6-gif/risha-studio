//! قوالب جاهزة: منحوتة بسطوح ناعمة ملونة (حقول مسافة + شبكة سطح)، وكل جزء مجسم منفصل تگدر تنحته وتعدله.
use crate::gen::Build;
use crate::math::*;
use crate::mesh::Mesh;

#[derive(Clone, Copy)]
enum Shape {
    /// كرة مفلطحة: المركز وأنصاف الأقطار
    Ball(V3, V3),
    /// كبسولة بنصف قطر لكل طرف
    Cap(V3, V3, f32, f32),
    /// صندوق بحواف مدورة: المركز، نص الأبعاد، التدوير
    Box(V3, V3, f32),
    /// دولاب/قرص: المركز، المحور (0 1 2)، نصف القطر، نص السمك
    Disc(V3, usize, f32, f32),
}

#[derive(Clone, Copy)]
struct Part {
    s: Shape,
    c: V3,
    /// نعومة اللحام ويا الي قبله
    k: f32,
}

fn ball(o: V3, r: V3, c: V3, k: f32) -> Part { Part { s: Shape::Ball(o, r), c, k } }
fn cap(a: V3, b: V3, ra: f32, rb: f32, c: V3, k: f32) -> Part { Part { s: Shape::Cap(a, b, ra, rb), c, k } }
fn bx(o: V3, h: V3, r: f32, c: V3, k: f32) -> Part { Part { s: Shape::Box(o, h, r), c, k } }
fn disc(o: V3, axis: usize, r: f32, h: f32, c: V3) -> Part { Part { s: Shape::Disc(o, axis, r, h), c, k: 0.0 } }

fn dist(s: &Shape, p: V3) -> f32 {
    match *s {
        Shape::Ball(o, r) => {
            let d = sub(p, o);
            let k0 = len([d[0] / r[0], d[1] / r[1], d[2] / r[2]]);
            let k1 = len([d[0] / (r[0] * r[0]), d[1] / (r[1] * r[1]), d[2] / (r[2] * r[2])]);
            if k1 < 1e-9 { -r[0].min(r[1]).min(r[2]) } else { k0 * (k0 - 1.0) / k1 }
        }
        Shape::Cap(a, b, ra, rb) => {
            let ab = sub(b, a);
            let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
            len(sub(p, add(a, mul(ab, t)))) - (ra + (rb - ra) * t)
        }
        Shape::Box(o, h, r) => {
            let d = sub(p, o);
            let q = [d[0].abs() - h[0] + r, d[1].abs() - h[1] + r, d[2].abs() - h[2] + r];
            len([q[0].max(0.0), q[1].max(0.0), q[2].max(0.0)]) + q[0].max(q[1]).max(q[2]).min(0.0) - r
        }
        Shape::Disc(o, axis, r, h) => {
            let d = sub(p, o);
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let round = h.min(r) * 0.45;
            let q = [(d[u] * d[u] + d[v] * d[v]).sqrt() - r + round, d[axis].abs() - h + round];
            (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2)).sqrt() + q[0].max(q[1]).min(0.0) - round
        }
    }
}

fn bounds(s: &Shape) -> (V3, V3) {
    match *s {
        Shape::Ball(o, r) => (sub(o, r), add(o, r)),
        Shape::Cap(a, b, ra, rb) => {
            let r = ra.max(rb);
            ([0, 1, 2].map(|i| a[i].min(b[i]) - r), [0, 1, 2].map(|i| a[i].max(b[i]) + r))
        }
        Shape::Box(o, h, _) => (sub(o, h), add(o, h)),
        Shape::Disc(o, axis, r, h) => {
            let mut e = [r; 3];
            e[axis] = h;
            (sub(o, e), add(o, e))
        }
    }
}

/// المسافة واللون بنقطة: اتحاد ناعم، واللون يتدرج بمنطقة اللحام
fn field(parts: &[Part], p: V3) -> (f32, V3) {
    let mut d = f32::MAX;
    let mut c = [1.0; 3];
    for part in parts {
        let e = dist(&part.s, p);
        if d == f32::MAX {
            (d, c) = (e, part.c);
        } else if part.k <= 0.0 {
            if e < d {
                (d, c) = (e, part.c);
            }
        } else {
            let h = (0.5 + 0.5 * (d - e) / part.k).clamp(0.0, 1.0);
            d = d + (e - d) * h - part.k * h * (1.0 - h);
            // حافة اللون أحد من حافة الشكل حتى ما يتوسخ
            let m = ((h - 0.5) * 3.0 + 0.5).clamp(0.0, 1.0);
            c = [0, 1, 2].map(|i| c[i] + (part.c[i] - c[i]) * m);
        }
    }
    (d, c)
}

/// شبكة سطح ناعمة من الأجزاء (surface nets)
fn skin(parts: &[Part], res: usize) -> Mesh {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in parts {
        let (a, b) = bounds(&p.s);
        lo = [0, 1, 2].map(|i| lo[i].min(a[i]));
        hi = [0, 1, 2].map(|i| hi[i].max(b[i]));
    }
    let cell = [0, 1, 2].map(|i| hi[i] - lo[i]).into_iter().fold(0.0f32, f32::max) / res as f32;
    let lo = sub(lo, [cell * 2.3; 3]);
    let n = [0, 1, 2].map(|i| ((hi[i] + cell * 2.3 - lo[i]) / cell).ceil() as usize + 1);
    let at = |i: usize, j: usize, k: usize| i + n[0] * (j + n[1] * k);
    let point = |i: usize, j: usize, k: usize| add(lo, [i as f32 * cell, j as f32 * cell, k as f32 * cell]);
    let mut v = vec![0.0f32; n[0] * n[1] * n[2]];
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                v[at(i, j, k)] = field(parts, point(i, j, k)).0;
            }
        }
    }
    let mut pos: Vec<V3> = Vec::new();
    let mut id = vec![u32::MAX; v.len()];
    for k in 0..n[2] - 1 {
        for j in 0..n[1] - 1 {
            for i in 0..n[0] - 1 {
                let corner = |c: usize| v[at(i + (c & 1), j + (c >> 1 & 1), k + (c >> 2))];
                let mut sum = [0.0; 3];
                let mut count = 0.0;
                for (a, b) in [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)] {
                    let (va, vb) = (corner(a), corner(b));
                    if (va < 0.0) != (vb < 0.0) {
                        let t = va / (va - vb);
                        let pa = [(a & 1) as f32, (a >> 1 & 1) as f32, (a >> 2) as f32];
                        let pb = [(b & 1) as f32, (b >> 1 & 1) as f32, (b >> 2) as f32];
                        sum = [0, 1, 2].map(|x| sum[x] + pa[x] + (pb[x] - pa[x]) * t);
                        count += 1.0;
                    }
                }
                if count > 0.0 {
                    id[at(i, j, k)] = pos.len() as u32;
                    pos.push(add(point(i, j, k), mul(sum, cell / count)));
                }
            }
        }
    }
    let mut tris = Vec::new();
    for k in 0..n[2] {
        for j in 0..n[1] {
            for i in 0..n[0] {
                let g = [i, j, k];
                let inside = v[at(i, j, k)] < 0.0;
                for axis in 0..3 {
                    let (u, w) = ((axis + 1) % 3, (axis + 2) % 3);
                    if g[axis] + 1 >= n[axis] || g[u] == 0 || g[w] == 0 {
                        continue;
                    }
                    let mut next = g;
                    next[axis] += 1;
                    if (v[at(next[0], next[1], next[2])] < 0.0) == inside {
                        continue;
                    }
                    let cellat = |du: usize, dw: usize| {
                        let mut c = g;
                        c[u] -= du;
                        c[w] -= dw;
                        id[at(c[0], c[1], c[2])]
                    };
                    let q = [cellat(1, 1), cellat(0, 1), cellat(0, 0), cellat(1, 0)];
                    if q.contains(&u32::MAX) {
                        continue;
                    }
                    let q = if inside { q } else { [q[3], q[2], q[1], q[0]] };
                    tris.push([q[0], q[1], q[2]]);
                    tris.push([q[0], q[2], q[3]]);
                }
            }
        }
    }
    // تنعيمة خفيفة تشيل أثر الشبكة، وبعدها نرجع النقاط على السطح
    let mut around = vec![([0.0f32; 3], 0.0f32); pos.len()];
    for _ in 0..2 {
        around.iter_mut().for_each(|a| *a = ([0.0; 3], 0.0));
        for t in &tris {
            for e in 0..3 {
                let (a, b) = (t[e] as usize, t[(e + 1) % 3] as usize);
                around[a].0 = add(around[a].0, pos[b]);
                around[a].1 += 1.0;
            }
        }
        for (p, (sum, count)) in pos.iter_mut().zip(&around) {
            if *count > 0.0 {
                *p = add(mul(*p, 0.4), mul(*sum, 0.6 / count));
            }
        }
    }
    let colors = pos.iter().map(|&p| field(parts, p).1).collect();
    let mut m = Mesh::new(pos, tris);
    m.paint.colors = colors;
    m
}

const SKIN: V3 = [0.93, 0.70, 0.54];
const HAIR: V3 = [0.16, 0.10, 0.08];
const WHITE: V3 = [0.95, 0.95, 0.93];
const BLACK: V3 = [0.08, 0.08, 0.09];
const RED: V3 = [0.80, 0.16, 0.14];
const BLUE: V3 = [0.16, 0.36, 0.72];
const SKY: V3 = [0.52, 0.76, 0.92];
const YELLOW: V3 = [0.97, 0.76, 0.18];
const GREEN: V3 = [0.30, 0.56, 0.22];
const LEAF: V3 = [0.22, 0.50, 0.20];
const WOOD: V3 = [0.52, 0.33, 0.18];
const DARK: V3 = [0.30, 0.19, 0.12];
const WALL: V3 = [0.92, 0.84, 0.68];
const ROOF: V3 = [0.70, 0.24, 0.17];
const STONE: V3 = [0.62, 0.60, 0.57];
const GREY: V3 = [0.72, 0.74, 0.78];
const ORANGE: V3 = [0.90, 0.50, 0.16];
const PINK: V3 = [0.90, 0.46, 0.58];

type Obj = (&'static str, Mesh);

fn tree_at(x: f32, z: f32, s: f32, leaf: V3) -> [Obj; 2] {
    let p = |a: f32, b: f32, c: f32| [x + a * s, b * s, z + c * s];
    let trunk = [
        cap(p(0.0, 0.0, 0.0), p(0.0, 1.0, 0.0), 0.16 * s, 0.09 * s, WOOD, 0.0),
        cap(p(0.0, 0.7, 0.0), p(-0.3, 1.25, 0.05), 0.07 * s, 0.04 * s, WOOD, 0.08 * s),
        cap(p(0.0, 0.8, 0.0), p(0.32, 1.3, -0.05), 0.07 * s, 0.04 * s, WOOD, 0.08 * s),
    ];
    let crown: Vec<Part> = [(0.0, 1.7, 0.0, 0.55), (-0.42, 1.45, 0.08, 0.38), (0.44, 1.5, -0.08, 0.4), (0.05, 2.1, 0.06, 0.36), (0.1, 1.5, 0.4, 0.34), (-0.1, 1.55, -0.4, 0.34)]
        .iter()
        .enumerate()
        .map(|(i, &(a, b, c, r))| {
            let t = 0.9 + 0.05 * (i % 4) as f32;
            ball(p(a, b, c), [r * s; 3], [leaf[0] * t, leaf[1] * t, leaf[2] * t], 0.09 * s)
        })
        .collect();
    [("جذع", skin(&trunk, 44)), ("ورق", skin(&crown, 64))]
}

fn person(girl: bool) -> Vec<Obj> {
    let shirt = if girl { PINK } else { BLUE };
    let pants = if girl { PINK } else { [0.22, 0.24, 0.32] };
    let mut body = vec![
        cap([0.0, 0.86, 0.0], [0.0, 1.18, 0.0], 0.17, 0.19, shirt, 0.0),
        cap([0.0, 1.2, 0.0], [0.0, 1.38, 0.0], 0.07, 0.065, SKIN, 0.03),
    ];
    for x in [-1.0f32, 1.0] {
        body.push(cap([0.17 * x, 1.17, 0.0], [0.3 * x, 0.94, 0.0], 0.075, 0.055, shirt, 0.06));
        body.push(cap([0.3 * x, 0.94, 0.0], [0.37 * x, 0.72, 0.03], 0.05, 0.04, SKIN, 0.025));
        // كف وأصابع
        body.push(ball([0.385 * x, 0.665, 0.035], [0.042, 0.058, 0.026], SKIN, 0.025));
        for f in 0..4 {
            let dx = (f as f32 - 1.5) * 0.019;
            body.push(cap([0.385 * x + dx, 0.63, 0.035], [0.395 * x + dx * 1.25, 0.575, 0.04], 0.0105, 0.009, SKIN, 0.008));
        }
        body.push(cap([0.355 * x, 0.69, 0.045], [0.325 * x, 0.64, 0.07], 0.015, 0.011, SKIN, 0.012));
    }
    let mut legs = Vec::new();
    for x in [-1.0f32, 1.0] {
        let leg = if girl { SKIN } else { pants };
        legs.push(cap([0.09 * x, 0.86, 0.0], [0.11 * x, 0.46, 0.0], 0.095, 0.065, pants, 0.05));
        legs.push(cap([0.11 * x, 0.46, 0.0], [0.12 * x, 0.11, 0.0], 0.06, 0.045, leg, 0.035));
        legs.push(ball([0.125 * x, 0.06, 0.06], [0.075, 0.06, 0.135], if girl { RED } else { DARK }, 0.015));
    }
    if !girl {
        legs.push(cap([-0.07, 0.86, 0.0], [0.07, 0.86, 0.0], 0.135, 0.135, pants, 0.06));
    }
    if girl {
        legs.push(cap([0.0, 0.94, 0.0], [0.0, 0.62, 0.0], 0.16, 0.28, PINK, 0.08));
    }
    let mut head = vec![
        ball([0.0, 1.58, 0.0], [0.23, 0.25, 0.22], SKIN, 0.0),
        ball([0.0, 1.50, 0.05], [0.18, 0.15, 0.17], SKIN, 0.09),
        ball([0.0, 1.55, 0.225], [0.032, 0.036, 0.04], [0.90, 0.62, 0.47], 0.025),
    ];
    for x in [-1.0f32, 1.0] {
        head.push(ball([0.232 * x, 1.56, 0.0], [0.035, 0.065, 0.045], SKIN, 0.02));
    }
    let mut hair = vec![
        ball([0.0, 1.70, -0.03], [0.25, 0.17, 0.235], HAIR, 0.0),
        ball([0.0, 1.61, -0.10], [0.235, 0.22, 0.17], HAIR, 0.08),
        ball([0.08, 1.755, 0.12], [0.15, 0.075, 0.11], HAIR, 0.06),
    ];
    if girl {
        for x in [-1.0f32, 1.0] {
            hair.push(cap([0.2 * x, 1.66, -0.08], [0.26 * x, 1.28, -0.09], 0.085, 0.055, HAIR, 0.07));
        }
    }
    let mut face = Vec::new();
    for x in [-1.0f32, 1.0] {
        face.push(ball([0.085 * x, 1.60, 0.197], [0.05, 0.043, 0.03], WHITE, 0.0));
        face.push(ball([0.085 * x, 1.598, 0.222], [0.024, 0.027, 0.013], [0.24, 0.14, 0.08], 0.0));
        face.push(ball([0.085 * x, 1.598, 0.233], [0.011, 0.012, 0.007], BLACK, 0.0));
        face.push(cap([0.045 * x, 1.665, 0.213], [0.135 * x, 1.668, 0.19], 0.011, 0.007, HAIR, 0.0));
    }
    face.push(cap([-0.05, 1.468, 0.206], [0.0, 1.452, 0.216], 0.01, 0.012, [0.68, 0.27, 0.25], 0.0));
    face.push(cap([0.0, 1.452, 0.216], [0.05, 1.468, 0.206], 0.012, 0.01, [0.68, 0.27, 0.25], 0.008));
    vec![("الجسم", skin(&body, 130)), ("الرجلين", skin(&legs, 100)), ("الراس", skin(&head, 96)), ("الشعر", skin(&hair, 80)), ("ملامح الوجه", skin(&face, 140))]
}

fn animal(bear: bool) -> Vec<Obj> {
    let fur = if bear { [0.55, 0.34, 0.18] } else { ORANGE };
    let belly = if bear { [0.86, 0.68, 0.48] } else { [0.97, 0.90, 0.80] };
    let mut body = vec![
        ball([0.0, 0.42, 0.0], [0.28, 0.34, 0.26], fur, 0.0),
        ball([0.0, 0.40, 0.13], [0.19, 0.25, 0.16], belly, 0.06),
    ];
    for x in [-1.0f32, 1.0] {
        body.push(cap([0.2 * x, 0.56, 0.05], [0.31 * x, 0.30, 0.17], 0.09, 0.07, fur, 0.07));
        body.push(cap([0.15 * x, 0.22, 0.04], [0.19 * x, 0.08, 0.22], 0.12, 0.085, fur, 0.07));
        body.push(ball([0.19 * x, 0.07, 0.28], [0.06, 0.05, 0.035], belly, 0.02));
    }
    if !bear {
        body.push(cap([0.0, 0.2, -0.22], [0.34, 0.24, -0.4], 0.07, 0.065, fur, 0.07));
        body.push(cap([0.34, 0.24, -0.4], [0.42, 0.62, -0.38], 0.065, 0.05, fur, 0.04));
    }
    let mut head = vec![ball([0.0, 0.92, 0.04], [0.28, 0.24, 0.24], fur, 0.0), ball([0.0, 0.85, 0.22], [0.14, 0.1, 0.11], belly, 0.04)];
    for x in [-1.0f32, 1.0] {
        if bear {
            head.push(ball([0.21 * x, 1.12, 0.02], [0.095, 0.095, 0.055], fur, 0.035));
            head.push(ball([0.21 * x, 1.12, 0.065], [0.052, 0.052, 0.022], belly, 0.015));
        } else {
            head.push(cap([0.15 * x, 1.07, 0.03], [0.23 * x, 1.29, 0.02], 0.095, 0.012, fur, 0.04));
            head.push(cap([0.16 * x, 1.09, 0.075], [0.22 * x, 1.23, 0.05], 0.045, 0.006, PINK, 0.012));
        }
    }
    let mut face = vec![ball([0.0, 0.885, 0.335], [0.042, 0.03, 0.025], if bear { BLACK } else { PINK }, 0.0)];
    for x in [-1.0f32, 1.0] {
        face.push(ball([0.1 * x, 0.965, 0.255], [0.04, 0.048, 0.028], BLACK, 0.0));
        face.push(ball([0.112 * x, 0.982, 0.28], [0.011, 0.011, 0.008], WHITE, 0.0));
        face.push(cap([0.0, 0.855, 0.335], [0.045 * x, 0.82, 0.318], 0.007, 0.006, BLACK, 0.0));
        if !bear {
            for (y, dy) in [(0.875, 0.03), (0.845, -0.02)] {
                face.push(cap([0.07 * x, y, 0.32], [0.27 * x, y + dy, 0.25], 0.0045, 0.003, DARK, 0.0));
            }
        }
    }
    vec![("الجسم", skin(&body, 110)), ("الراس", skin(&head, 100)), ("ملامح الوجه", skin(&face, 130))]
}

fn wheels(spots: &[(f32, f32)], r: f32) -> Vec<Part> {
    let mut w = Vec::new();
    for &(x, z) in spots {
        w.push(disc([x, r, z], 2, r, 0.11, BLACK));
        w.push(disc([x, r, z + 0.085 * z.signum()], 2, r * 0.55, 0.045, GREY));
        w.push(disc([x, r, z + 0.125 * z.signum()], 2, r * 0.16, 0.025, DARK));
    }
    w
}

fn car() -> Vec<Obj> {
    let body = [
        bx([0.0, 0.52, 0.0], [1.1, 0.22, 0.52], 0.17, RED, 0.0),
        cap([-0.4, 0.8, 0.0], [0.22, 0.82, 0.0], 0.3, 0.3, RED, 0.2),
        bx([-0.1, 0.9, 0.0], [0.55, 0.2, 0.45], 0.18, RED, 0.15),
    ];
    let glass = [
        bx([-0.35, 0.93, 0.0], [0.22, 0.13, 0.47], 0.08, SKY, 0.0),
        bx([0.18, 0.93, 0.0], [0.22, 0.13, 0.47], 0.08, SKY, 0.0),
        bx([-0.08, 0.93, 0.0], [0.57, 0.12, 0.38], 0.08, SKY, 0.0),
    ];
    let mut lights = Vec::new();
    for z in [-0.3f32, 0.3] {
        lights.push(ball([1.09, 0.56, z], [0.05, 0.08, 0.11], [1.0, 0.93, 0.55], 0.0));
        lights.push(ball([-1.09, 0.56, z], [0.04, 0.07, 0.10], [0.95, 0.35, 0.1], 0.0));
    }
    let bumpers = [bx([1.12, 0.38, 0.0], [0.07, 0.07, 0.5], 0.05, GREY, 0.0), bx([-1.12, 0.38, 0.0], [0.07, 0.07, 0.5], 0.05, GREY, 0.0)];
    vec![
        ("هيكل السيارة", skin(&body, 110)),
        ("الجام", skin(&glass, 90)),
        ("العجلات", skin(&wheels(&[(-0.7, -0.52), (0.7, -0.52), (-0.7, 0.52), (0.7, 0.52)], 0.27), 130)),
        ("الأضوية", skin(&lights, 130)),
        ("الدعامية", skin(&bumpers, 100)),
    ]
}

fn plane() -> Vec<Obj> {
    let body = [
        cap([-1.2, 1.0, 0.0], [0.9, 1.0, 0.0], 0.16, 0.33, WHITE, 0.0),
        ball([1.0, 1.0, 0.0], [0.42, 0.33, 0.33], WHITE, 0.1),
        bx([-0.1, 0.9, 0.0], [1.1, 0.06, 0.28], 0.05, BLUE, 0.04),
    ];
    let mut wings = Vec::new();
    for z in [-1.0f32, 1.0] {
        wings.push(cap([0.25, 0.95, 0.2 * z], [-0.25, 1.05, 1.6 * z], 0.09, 0.045, BLUE, 0.0));
        wings.push(cap([-0.1, 0.95, 0.2 * z], [-0.4, 1.05, 1.55 * z], 0.08, 0.04, BLUE, 0.12));
        wings.push(cap([-1.05, 1.05, 0.1 * z], [-1.3, 1.08, 0.6 * z], 0.07, 0.035, BLUE, 0.05));
    }
    wings.push(cap([-1.02, 1.05, 0.0], [-1.32, 1.62, 0.0], 0.12, 0.05, RED, 0.05));
    let mut windows = vec![ball([1.17, 1.15, 0.0], [0.2, 0.13, 0.22], [0.25, 0.45, 0.62], 0.0)];
    for i in 0..6 {
        let x = -0.55 + i as f32 * 0.22;
        for z in [-1.0f32, 1.0] {
            let r = 0.225 + (x + 1.2) * 0.042;
            windows.push(ball([x, 1.08, r * z], [0.055, 0.065, 0.035], SKY, 0.0));
        }
    }
    let prop = [
        ball([1.43, 1.0, 0.0], [0.09, 0.09, 0.09], GREY, 0.0),
        cap([1.46, 1.0, 0.0], [1.46, 1.42, 0.08], 0.035, 0.055, DARK, 0.02),
        cap([1.46, 1.0, 0.0], [1.46, 0.58, -0.08], 0.035, 0.055, DARK, 0.02),
    ];
    let mut gear = wheels(&[(0.45, -0.34), (0.45, 0.34)], 0.15);
    gear.push(cap([0.45, 0.2, -0.3], [0.35, 0.8, -0.1], 0.035, 0.035, GREY, 0.0));
    gear.push(cap([0.45, 0.2, 0.3], [0.35, 0.8, 0.1], 0.035, 0.035, GREY, 0.0));
    vec![("بدن الطيارة", skin(&body, 120)), ("الأجنحة", skin(&wings, 130)), ("الشبابيك", skin(&windows, 130)), ("المروحة", skin(&prop, 90)), ("العجلات", skin(&gear, 100))]
}

fn house() -> Vec<Obj> {
    let mut walls = Build::default();
    walls.cuboid([-1.4, 0.0, -1.0], [1.4, 1.7, 1.0], WALL);
    let roof = crate::gen::roof(3.1, 2.4, 0.95, 0);
    let mut top = Build::default();
    top.append(&roof, [0.0, 1.7, 0.0], 1.0, 0.0);
    let mut roofm = top.mesh();
    roofm.paint.colors = vec![ROOF; roofm.pos.len()];
    let door = [bx([0.0, 0.55, 1.02], [0.28, 0.55, 0.05], 0.04, DARK, 0.0), ball([0.17, 0.55, 1.09], [0.035; 3], YELLOW, 0.0)];
    let mut windows = Vec::new();
    for x in [-0.85f32, 0.85] {
        windows.push(bx([x, 0.95, 1.01], [0.33, 0.33, 0.035], 0.03, WHITE, 0.0));
        windows.push(bx([x, 0.95, 1.03], [0.27, 0.27, 0.03], 0.02, [1.0, 0.86, 0.45], 0.0));
        windows.push(bx([x, 0.95, 1.055], [0.018, 0.28, 0.02], 0.01, WHITE, 0.0));
        windows.push(bx([x, 0.95, 1.055], [0.28, 0.018, 0.02], 0.01, WHITE, 0.0));
    }
    let chimney = [bx([0.75, 2.45, -0.25], [0.15, 0.42, 0.15], 0.03, [0.60, 0.28, 0.20], 0.0), bx([0.75, 2.89, -0.25], [0.19, 0.05, 0.19], 0.02, STONE, 0.0)];
    let ground = [bx([0.0, -0.08, 0.35], [2.6, 0.08, 2.1], 0.06, GREEN, 0.0), bx([0.0, 0.0, 1.75], [0.34, 0.025, 0.72], 0.02, STONE, 0.0)];
    let mut out = vec![
        ("الحيطان", walls.mesh()),
        ("السقف", roofm),
        ("الباب", skin(&door, 90)),
        ("الشبابيك", skin(&windows, 150)),
        ("المدخنة", skin(&chimney, 60)),
        ("الأرض", skin(&ground, 120)),
    ];
    out.extend(tree_at(-2.0, 0.2, 0.8, LEAF));
    out
}

fn garden() -> Vec<Obj> {
    let mut out: Vec<Obj> = Vec::new();
    let ground = [bx([0.0, -0.08, 0.0], [2.8, 0.08, 2.2], 0.07, GREEN, 0.0), bx([0.0, 0.0, 0.3], [2.7, 0.02, 0.28], 0.02, [0.80, 0.70, 0.52], 0.0)];
    out.push(("الأرض", skin(&ground, 120)));
    out.extend(tree_at(-1.8, -1.0, 1.0, LEAF));
    out.extend(tree_at(1.9, -1.2, 0.85, [0.34, 0.55, 0.16]));
    let mut stems = Vec::new();
    let mut flowers = Vec::new();
    let tones = [RED, YELLOW, PINK, [0.55, 0.30, 0.75], WHITE, ORANGE];
    for i in 0..18 {
        let x = -2.3 + (i % 9) as f32 * 0.57 + (i / 9) as f32 * 0.2;
        let z = if i < 9 { 1.15 } else { 1.65 };
        let h = 0.26 + 0.05 * (i % 3) as f32;
        stems.push(cap([x, 0.0, z], [x, h, z], 0.018, 0.014, LEAF, 0.0));
        stems.push(ball([x + 0.06, h * 0.45, z], [0.07, 0.018, 0.035], LEAF, 0.012));
        let c = tones[i % tones.len()];
        for p in 0..5 {
            let a = p as f32 * std::f32::consts::TAU / 5.0;
            flowers.push(ball([x + a.cos() * 0.06, h + 0.015, z + a.sin() * 0.06], [0.05, 0.024, 0.05], c, 0.0));
        }
        flowers.push(ball([x, h + 0.035, z], [0.032; 3], if i % tones.len() == 1 { ORANGE } else { YELLOW }, 0.0));
    }
    out.push(("السيقان", skin(&stems, 180)));
    out.push(("الورد", skin(&flowers, 200)));
    let bench = [
        bx([0.0, 0.42, -1.0], [0.75, 0.045, 0.24], 0.03, WOOD, 0.0),
        bx([0.0, 0.78, -1.24], [0.75, 0.15, 0.04], 0.03, WOOD, 0.0),
        cap([-0.62, 0.0, -0.85], [-0.62, 0.42, -0.85], 0.04, 0.04, DARK, 0.0),
        cap([0.62, 0.0, -0.85], [0.62, 0.42, -0.85], 0.04, 0.04, DARK, 0.0),
        cap([-0.62, 0.0, -1.18], [-0.62, 0.85, -1.24], 0.04, 0.04, DARK, 0.0),
        cap([0.62, 0.0, -1.18], [0.62, 0.85, -1.24], 0.04, 0.04, DARK, 0.0),
    ];
    out.push(("المصطبة", skin(&bench, 110)));
    out
}

fn room_base(floor: V3, wall: V3) -> Vec<Obj> {
    let mut b = Build::default();
    b.cuboid([-2.2, -0.12, -1.8], [2.2, 0.0, 1.8], floor);
    let mut w = Build::default();
    w.cuboid([-2.2, 0.0, -1.92], [2.2, 2.4, -1.8], wall);
    w.cuboid([-2.32, 0.0, -1.92], [-2.2, 2.4, 1.8], [wall[0] * 0.93, wall[1] * 0.93, wall[2] * 0.93]);
    let window = [
        bx([0.75, 1.5, -1.79], [0.52, 0.47, 0.03], 0.02, WHITE, 0.0),
        bx([0.75, 1.5, -1.765], [0.46, 0.41, 0.02], 0.01, SKY, 0.0),
        bx([0.75, 1.5, -1.74], [0.022, 0.42, 0.02], 0.01, WHITE, 0.0),
        bx([0.75, 1.5, -1.74], [0.46, 0.022, 0.02], 0.01, WHITE, 0.0),
    ];
    vec![("الأرضية", b.mesh()), ("الحيطان", w.mesh()), ("الشباك", skin(&window, 130))]
}

fn bedroom() -> Vec<Obj> {
    let mut out = room_base([0.60, 0.42, 0.26], [0.72, 0.82, 0.90]);
    let frame = [
        bx([-1.15, 0.2, -0.65], [0.65, 0.14, 1.05], 0.05, WOOD, 0.0),
        bx([-1.15, 0.55, -1.7], [0.68, 0.5, 0.07], 0.06, DARK, 0.0),
    ];
    let bed = [bx([-1.15, 0.42, -0.65], [0.61, 0.12, 1.0], 0.1, WHITE, 0.0), bx([-1.15, 0.48, -0.35], [0.64, 0.1, 0.72], 0.09, BLUE, 0.01)];
    let pillow = [ball([-1.15, 0.6, -1.38], [0.38, 0.11, 0.2], WHITE, 0.0)];
    let side = [bx([-0.22, 0.28, -1.52], [0.22, 0.28, 0.22], 0.03, WOOD, 0.0), ball([-0.22, 0.32, -1.28], [0.035; 3], YELLOW, 0.0)];
    let lamp = [
        disc([-0.22, 0.58, -1.52], 1, 0.11, 0.025, DARK),
        cap([-0.22, 0.58, -1.52], [-0.22, 0.86, -1.52], 0.02, 0.02, DARK, 0.0),
        cap([-0.22, 0.86, -1.52], [-0.22, 1.06, -1.52], 0.18, 0.11, [1.0, 0.82, 0.40], 0.0),
    ];
    let closet = [
        bx([1.65, 0.95, -0.35], [0.35, 0.95, 0.62], 0.05, WOOD, 0.0),
        bx([1.29, 0.95, -0.66], [0.02, 0.85, 0.28], 0.01, DARK, 0.0),
        bx([1.29, 0.95, -0.04], [0.02, 0.85, 0.28], 0.01, DARK, 0.0),
        ball([1.25, 0.95, -0.42], [0.03; 3], GREY, 0.0),
        ball([1.25, 0.95, -0.28], [0.03; 3], GREY, 0.0),
    ];
    let rug = [disc([0.25, 0.015, 0.55], 1, 0.9, 0.02, [0.86, 0.35, 0.30]), disc([0.25, 0.03, 0.55], 1, 0.6, 0.015, YELLOW)];
    out.extend([
        ("هيكل السرير", skin(&frame, 100)),
        ("الفراش", skin(&bed, 110)),
        ("المخدة", skin(&pillow, 56)),
        ("الكومدينو", skin(&side, 60)),
        ("الأباجورة", skin(&lamp, 80)),
        ("الدولاب", skin(&closet, 120)),
        ("السجادة", skin(&rug, 100)),
    ]);
    out
}

fn living() -> Vec<Obj> {
    let mut out = room_base([0.72, 0.66, 0.58], [0.94, 0.86, 0.70]);
    let teal = [0.14, 0.48, 0.50];
    let mut sofa = vec![
        bx([-0.6, 0.32, -1.25], [1.05, 0.18, 0.46], 0.09, teal, 0.0),
        bx([-0.6, 0.74, -1.6], [1.05, 0.34, 0.14], 0.12, teal, 0.05),
    ];
    for x in [-1.68f32, 0.48] {
        sofa.push(bx([x, 0.5, -1.25], [0.14, 0.26, 0.48], 0.11, teal, 0.04));
    }
    for x in [-1.08f32, -0.12] {
        sofa.push(bx([x, 0.54, -1.18], [0.46, 0.1, 0.38], 0.09, [0.20, 0.58, 0.60], 0.012));
    }
    let cushions = [ball([-1.35, 0.8, -1.4], [0.22, 0.22, 0.1], YELLOW, 0.0), ball([0.15, 0.8, -1.4], [0.22, 0.22, 0.1], ORANGE, 0.0)];
    let table = [
        disc([-0.6, 0.42, -0.15], 1, 0.52, 0.035, WOOD),
        cap([-0.6, 0.02, -0.15], [-0.6, 0.4, -0.15], 0.09, 0.07, DARK, 0.0),
        disc([-0.6, 0.03, -0.15], 1, 0.28, 0.025, DARK),
    ];
    let vase = [
        ball([-0.6, 0.57, -0.15], [0.09, 0.12, 0.09], [0.85, 0.30, 0.25], 0.0),
        cap([-0.6, 0.6, -0.15], [-0.6, 0.75, -0.15], 0.035, 0.045, [0.85, 0.30, 0.25], 0.04),
        cap([-0.6, 0.75, -0.15], [-0.68, 0.98, -0.12], 0.01, 0.008, LEAF, 0.0),
        cap([-0.6, 0.75, -0.15], [-0.5, 0.95, -0.2], 0.01, 0.008, LEAF, 0.0),
        ball([-0.68, 1.0, -0.12], [0.065, 0.045, 0.065], PINK, 0.0),
        ball([-0.5, 0.97, -0.2], [0.065, 0.045, 0.065], YELLOW, 0.0),
    ];
    let lamp = [
        disc([1.55, 0.03, -1.4], 1, 0.22, 0.03, DARK),
        cap([1.55, 0.05, -1.4], [1.55, 1.45, -1.4], 0.025, 0.025, DARK, 0.0),
        cap([1.55, 1.42, -1.4], [1.55, 1.75, -1.4], 0.26, 0.15, [1.0, 0.84, 0.45], 0.0),
    ];
    let shelf = [
        bx([-2.08, 1.55, -0.2], [0.14, 0.035, 0.75], 0.015, WOOD, 0.0),
        bx([-2.08, 1.72, -0.65], [0.1, 0.16, 0.05], 0.015, RED, 0.0),
        bx([-2.08, 1.70, -0.52], [0.1, 0.14, 0.05], 0.015, BLUE, 0.0),
        bx([-2.08, 1.73, -0.39], [0.1, 0.17, 0.05], 0.015, GREEN, 0.0),
        ball([-2.08, 1.7, 0.2], [0.12; 3], ORANGE, 0.0),
    ];
    let rug = [bx([-0.6, 0.012, -0.05], [1.35, 0.015, 0.85], 0.012, [0.60, 0.22, 0.24], 0.0)];
    out.extend([
        ("القنفة", skin(&sofa, 130)),
        ("المخاد", skin(&cushions, 90)),
        ("الميز", skin(&table, 80)),
        ("المزهرية", skin(&vase, 100)),
        ("اللمبة", skin(&lamp, 100)),
        ("الرف", skin(&shelf, 110)),
        ("السجادة", skin(&rug, 110)),
    ]);
    out
}

fn boat() -> Vec<Obj> {
    let water = [bx([0.0, -0.06, 0.0], [2.6, 0.1, 1.9], 0.08, [0.14, 0.45, 0.68], 0.0)];
    let hull = [
        cap([-0.85, 0.28, 0.0], [0.55, 0.28, 0.0], 0.34, 0.36, RED, 0.0),
        cap([0.55, 0.3, 0.0], [1.35, 0.48, 0.0], 0.32, 0.05, RED, 0.18),
        bx([-0.05, 0.5, 0.0], [1.05, 0.09, 0.38], 0.08, WHITE, 0.03),
    ];
    let cabin = [bx([-0.55, 0.78, 0.0], [0.36, 0.25, 0.28], 0.09, WHITE, 0.0), bx([-0.55, 1.05, 0.0], [0.44, 0.04, 0.34], 0.03, BLUE, 0.0)];
    let windows = [ball([-0.55, 0.82, 0.285], [0.11, 0.11, 0.025], SKY, 0.0), ball([-0.55, 0.82, -0.285], [0.11, 0.11, 0.025], SKY, 0.0)];
    let mast = [cap([0.25, 0.5, 0.0], [0.25, 2.25, 0.0], 0.04, 0.03, DARK, 0.0), ball([0.25, 2.28, 0.0], [0.06; 3], YELLOW, 0.0)];
    let mut sail = Build::default();
    for (a, b, c, col) in [([0.31, 2.1, 0.0], [0.31, 0.85, 0.0], [1.3, 0.85, 0.0], WHITE), ([0.19, 1.95, 0.0], [-0.12, 1.15, 0.0], [0.19, 1.15, 0.0], YELLOW)] {
        sail.tri([a, b, c], col);
        sail.tri([a, c, b], col);
    }
    vec![("الماي", skin(&water, 90)), ("بدن القارب", skin(&hull, 120)), ("الكابينة", skin(&cabin, 80)), ("شبابيك", skin(&windows, 90)), ("الصاري", skin(&mast, 130)), ("الشراع", sail.mesh())]
}

fn rocket() -> Vec<Obj> {
    let body = [cap([0.0, 0.75, 0.0], [0.0, 1.7, 0.0], 0.36, 0.34, WHITE, 0.0), cap([0.0, 1.75, 0.0], [0.0, 2.45, 0.0], 0.31, 0.03, RED, 0.12)];
    let mut fins = vec![disc([0.0, 0.42, 0.0], 1, 0.24, 0.09, GREY)];
    for (x, z) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        fins.push(cap([0.3 * x, 0.95, 0.3 * z], [0.62 * x, 0.35, 0.62 * z], 0.09, 0.05, BLUE, 0.0));
    }
    let glass = [disc([0.0, 1.45, 0.335], 2, 0.17, 0.045, GREY), disc([0.0, 1.45, 0.37], 2, 0.115, 0.03, SKY)];
    let fire = [cap([0.0, 0.32, 0.0], [0.0, -0.22, 0.0], 0.2, 0.02, ORANGE, 0.0), cap([0.0, 0.32, 0.0], [0.0, 0.0, 0.16], 0.1, 0.02, YELLOW, 0.08)];
    vec![("بدن الصاروخ", skin(&body, 100)), ("الزعانف", skin(&fins, 100)), ("الشباك", skin(&glass, 70)), ("النار", skin(&fire, 70))]
}

pub const TEMPLATES: [&str; 12] = ["بيت", "سيارة", "طيارة", "أشجار", "حديقة", "غرفة نوم", "صالة", "ولد", "بنت", "قطة", "دب", "قارب"];
pub const EXTRA: [&str; 1] = ["صاروخ"];

pub fn count() -> usize { TEMPLATES.len() + EXTRA.len() }

pub fn build(kind: usize) -> Vec<Obj> {
    match kind {
        0 => house(),
        1 => car(),
        2 => plane(),
        3 => [tree_at(-1.1, 0.0, 1.0, LEAF), tree_at(0.2, -0.5, 1.25, [0.18, 0.44, 0.2]), tree_at(1.35, 0.2, 0.8, [0.45, 0.58, 0.14])].into_iter().flatten().collect(),
        4 => garden(),
        5 => bedroom(),
        6 => living(),
        7 => person(false),
        8 => person(true),
        9 => animal(false),
        10 => animal(true),
        11 => boat(),
        12 => rocket(),
        _ => Vec::new(),
    }
}
