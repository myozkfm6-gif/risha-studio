//! الخطوط: التنعيم (المثبّت)، التبسيط، حساب الحافة الخارجية بالضغط، الاختبار باللمس والمسح.
use crate::geom::*;
use crate::model::*;

/// مثبّت الخط: متوسط متحرك أسي على النقاط (قوة 0..1). يحافظ على أول وآخر نقطة.
pub fn stabilize(pts: &[Pt], strength: f32) -> Vec<Pt> {
    let s = strength.clamp(0.0, 0.95);
    if pts.len() < 3 || s <= 0.0 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(pts.len());
    let mut cur = pts[0];
    out.push(cur);
    for p in &pts[1..pts.len() - 1] {
        cur = Pt { x: cur.x * s + p.x * (1.0 - s), y: cur.y * s + p.y * (1.0 - s), p: cur.p * s + p.p * (1.0 - s) };
        out.push(cur);
    }
    out.push(*pts.last().unwrap());
    out
}

/// تبسيط Ramer–Douglas–Peucker مع الحفاظ على الضغط.
pub fn simplify(pts: &[Pt], eps: f32) -> Vec<Pt> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    *keep.last_mut().unwrap() = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    let e2 = eps * eps;
    while let Some((a, b)) = stack.pop() {
        let mut best = (0usize, 0f32);
        for i in a + 1..b {
            let (d, _) = seg_dist2(pts[i].x, pts[i].y, pts[a].x, pts[a].y, pts[b].x, pts[b].y);
            // نحافظ أيضاً على تغيّر الضغط الواضح
            let dp = (pts[i].p - (pts[a].p + pts[b].p) * 0.5).abs() * 40.0;
            let d = d.max(dp * dp);
            if d > best.1 {
                best = (i, d);
            }
        }
        if best.1 > e2 {
            keep[best.0] = true;
            stack.push((a, best.0));
            stack.push((best.0, b));
        }
    }
    pts.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

/// عرض النقطة حسب الفرشاة والضغط.
pub fn point_width(brush: Brush, base: f32, p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    match brush {
        Brush::Pen => base * (0.25 + 0.75 * p),
        Brush::Ink => base * (0.08 + 0.92 * p * p),
        Brush::Pencil => base * (0.6 + 0.4 * p),
        Brush::Marker => base,
        Brush::Chalk => base * (0.7 + 0.3 * p),
        Brush::Charcoal => base * (0.5 + 0.5 * p),
        Brush::Watercolor => base * (0.6 + 0.4 * p),
        Brush::Spray => base,
        Brush::Crayon => base * (0.8 + 0.2 * p),
    }
}

/// الحافة الخارجية لخط بعرض متغير كمضلع مغلق (مع أطراف دائرية). الإحداثيات بعد التشويه.
pub fn outline(brush: Brush, width: f32, pts: &[(f32, f32, f32)]) -> Vec<(f32, f32)> {
    outline_mul(brush, width, pts, &[])
}

/// مثل outline بس كل نقطة عرضها يتضرب بـ mul[i] (للأطراف الرفيعة وغيرها). mul فارغ = 1.
pub fn outline_mul(brush: Brush, width: f32, pts: &[(f32, f32, f32)], mul: &[f32]) -> Vec<(f32, f32)> {
    outline_caps(brush, width, pts, mul, false)
}

/// مثل outline_mul ويا اختيار نهايات الخط: `flat` = مقطوعة بالضبط عند آخر نقطة بدل نص دائرة.
pub fn outline_caps(brush: Brush, width: f32, pts: &[(f32, f32, f32)], mul: &[f32], flat: bool) -> Vec<(f32, f32)> {
    let m = |i: usize| mul.get(i).copied().unwrap_or(1.0);
    let n = pts.len();
    if n == 0 {
        return vec![];
    }
    let cap = |cx: f32, cy: f32, r: f32, a0: f32, out: &mut Vec<(f32, f32)>| {
        let steps = 8;
        for k in 0..=steps {
            let a = a0 - std::f32::consts::PI * k as f32 / steps as f32;
            out.push((cx + r * a.cos(), cy + r * a.sin()));
        }
    };
    if n == 1 {
        let r = point_width(brush, width, pts[0].2) * 0.5 * m(0);
        let mut out = vec![];
        cap(pts[0].0, pts[0].1, r, 0.0, &mut out);
        cap(pts[0].0, pts[0].1, r, std::f32::consts::PI, &mut out);
        return out;
    }
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let (x, y, p) = pts[i];
        let (px, py, _) = pts[i.saturating_sub(1)];
        let (nx, ny, _) = pts[(i + 1).min(n - 1)];
        let (mut tx, mut ty) = (nx - px, ny - py);
        let l = (tx * tx + ty * ty).sqrt();
        if l < 1e-6 {
            tx = 1.0;
            ty = 0.0;
        } else {
            tx /= l;
            ty /= l;
        }
        let r = point_width(brush, width, p) * 0.5 * m(i);
        // زاوية حادة: وصلة دائرية بسمك كامل (المتوسط وحده يخنق الخط عند الزاوية)
        if i > 0 && i + 1 < n {
            let (ax, ay, bx, by) = (x - px, y - py, nx - x, ny - y);
            let (la, lb) = (ax.hypot(ay), bx.hypot(by));
            if la > 1e-4 && lb > 1e-4 {
                let (ax, ay, bx, by) = (ax / la, ay / la, bx / lb, by / lb);
                if ax * bx + ay * by < 0.906 {
                    let turn = (ax * by - ay * bx).atan2(ax * bx + ay * by);
                    // عمود اليسار = (-y, x)؛ الجهة الخارجية عكس جهة اللف
                    let sg = if turn > 0.0 { -1.0 } else { 1.0 };
                    let a0 = (sg * ax).atan2(-sg * ay);
                    let steps = (turn.abs() / 0.5).ceil().max(1.0) as usize;
                    let (outer, inner) = if turn > 0.0 { (&mut right, &mut left) } else { (&mut left, &mut right) };
                    for k in 0..=steps {
                        let a = a0 + turn * k as f32 / steps as f32;
                        outer.push((x + r * a.cos(), y + r * a.sin()));
                    }
                    inner.push((x + sg * ay * r, y - sg * ax * r));
                    inner.push((x, y));
                    inner.push((x + sg * by * r, y - sg * bx * r));
                    continue;
                }
            }
        }
        left.push((x - ty * r, y + tx * r));
        right.push((x + ty * r, y - tx * r));
    }
    let mut out = Vec::with_capacity(n * 2 + 20);
    out.extend_from_slice(&left);
    // طرف النهاية
    let (ex, ey, ep) = pts[n - 1];
    let (bx, by, _) = pts[n - 2];
    let a_end = (ey - by).atan2(ex - bx) + std::f32::consts::FRAC_PI_2;
    if !flat { cap(ex, ey, point_width(brush, width, ep) * 0.5 * m(n - 1), a_end, &mut out); }
    out.extend(right.iter().rev());
    let (sx, sy, sp) = pts[0];
    let (s2x, s2y, _) = pts[1];
    let a_start = (sy - s2y).atan2(sx - s2x) + std::f32::consts::FRAC_PI_2;
    if !flat { cap(sx, sy, point_width(brush, width, sp) * 0.5 * m(0), a_start, &mut out); }
    out
}

pub fn bbox(pts: &[Pt]) -> Option<(f32, f32, f32, f32)> {
    let mut it = pts.iter();
    let f = it.next()?;
    let mut b = (f.x, f.y, f.x, f.y);
    for p in it {
        b.0 = b.0.min(p.x);
        b.1 = b.1.min(p.y);
        b.2 = b.2.max(p.x);
        b.3 = b.3.max(p.y);
    }
    Some(b)
}

/// هل يمر الخط (بإحداثياته المعروضة) قرب نقطة؟
pub fn hit(stroke_pts: &[(f32, f32)], half_width: f32, closed_fill: bool, x: f32, y: f32, tol: f32) -> bool {
    if closed_fill && point_in_polygon(x, y, stroke_pts) {
        return true;
    }
    let r = half_width + tol;
    let r2 = r * r;
    if stroke_pts.len() == 1 {
        return dist2(x, y, stroke_pts[0].0, stroke_pts[0].1) <= r2;
    }
    stroke_pts.windows(2).any(|w| seg_dist2(x, y, w[0].0, w[0].1, w[1].0, w[1].1).0 <= r2)
}

/// يمسح نقاط الخط داخل دائرة ويقسمه لقطع. يعيد None إذا لم يتأثر.
pub fn erase_split(s: &Stroke, x: f32, y: f32, radius: f32) -> Option<Vec<Vec<usize>>> {
    let r2 = radius * radius;
    let mut touched = false;
    let mut runs: Vec<Vec<usize>> = vec![];
    let mut cur: Vec<usize> = vec![];
    for (i, p) in s.points.iter().enumerate() {
        let near = dist2(p.x, p.y, x, y) <= r2
            || (i > 0 && seg_dist2(x, y, s.points[i - 1].x, s.points[i - 1].y, p.x, p.y).0 <= r2 * 0.25);
        if near {
            touched = true;
            if !cur.is_empty() {
                runs.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(i);
        }
    }
    if !cur.is_empty() {
        runs.push(cur);
    }
    if !touched {
        return None;
    }
    Some(runs.into_iter().filter(|r| r.len() >= 2).collect())
}

#[cfg(test)]
mod join_tests {
    use super::*;
    #[test]
    fn sharp_corner_keeps_full_width() {
        // زاوية قائمة وزاوية راجعة تقريباً: كل نقطة على الخط لازم يكون حولها سمك كامل
        for (cx, cy) in [(100.0f32, 80.0f32), (100.0, -80.0), (10.0, 12.0)] {
            let pts = [(0.0, 0.0, 1.0), (100.0, 0.0, 1.0), (cx, cy, 1.0)];
            let poly = outline(Brush::Marker, 20.0, &pts);
            // الطرف الخارجي للزاوية: دائرة كاملة نصف قطرها 10 حول الزاوية
            for k in 0..16 {
                let a = k as f32 / 16.0 * std::f32::consts::TAU;
                let (x, y) = (100.0 + 9.3 * a.cos(), 9.3 * a.sin());
                let mut w = 0i32;
                for i in 0..poly.len() {
                    let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
                    let c = (q.0 - p.0) * (y - p.1) - (x - p.0) * (q.1 - p.1);
                    if p.1 <= y && q.1 > y && c > 0.0 { w += 1; } else if p.1 > y && q.1 <= y && c < 0.0 { w -= 1; }
                }
                assert!(w != 0, "فراغ بالزاوية {a} للشكل {cx},{cy}");
            }
        }
    }
}
