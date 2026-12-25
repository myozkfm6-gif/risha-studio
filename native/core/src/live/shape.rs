//! من قناع لمضلع ناعم: مربعات متحركة (marching squares) على حقل 0..1، تنعيم يحافظ على الزوايا، وأقل نقاط.
use super::*;

/// حقل صغير بحدود، برا الحدود صفر.
pub struct Field { pub x0: i32, pub y0: i32, pub w: usize, pub h: usize, pub v: Vec<f32> }
impl Field {
    pub fn new(bb: [f32; 4], pad: i32) -> Field { let (x0, y0) = (bb[0].floor() as i32 - pad, bb[1].floor() as i32 - pad); let (w, h) = ((bb[2].ceil() as i32 + pad - x0) as usize, (bb[3].ceil() as i32 + pad - y0) as usize); Field { x0, y0, w, h, v: vec![0.0; w * h] } }
    pub fn at(&self, x: i32, y: i32) -> f32 { let (a, b) = (x - self.x0, y - self.y0); if a < 0 || b < 0 || a >= self.w as i32 || b >= self.h as i32 { 0.0 } else { self.v[b as usize * self.w + a as usize] } }
    pub fn set(&mut self, x: i32, y: i32, v: f32) { let (a, b) = (x - self.x0, y - self.y0); if a >= 0 && b >= 0 && a < self.w as i32 && b < self.h as i32 { self.v[b as usize * self.w + a as usize] = v; } }
}

/// خطوط الكنتور المغلقة عند 0.5. الخارجية موجبة المساحة والفتحات سالبة (بعد التوحيد).
pub fn contours(f: &Field) -> Vec<Vec<P>> {
    let iso = 0.5; let (w, h) = (f.w as i32, f.h as i32); let g = |x: i32, y: i32| if x < 0 || y < 0 || x >= w || y >= h { 0.0 } else { f.v[(y * w + x) as usize] };
    // كل ضلع بيه عبور إله نقطة وحدة؛ نربط ضلع بضلع. الحشوة على يسار الاتجاه
    let key = |x: i32, y: i32, v: bool| ((y + 1) as i64 * (w as i64 + 3) + (x + 1) as i64) * 2 + v as i64; let mut next: std::collections::BTreeMap<i64, Vec<(i64, P)>> = Default::default();
    for y in -1..h { for x in -1..w { let c = [g(x, y), g(x + 1, y), g(x + 1, y + 1), g(x, y + 1)]; let k = (0..4).filter(|i| c[*i] > iso).fold(0, |k, i| k | 1 << i); if k == 0 || k == 15 { continue; }
        let t = |a: f32, b: f32| ((iso - a) / (b - a)).clamp(0.02, 0.98);
        let e = [(key(x, y, false), (x as f32 + t(c[0], c[1]), y as f32)), (key(x + 1, y, true), (x as f32 + 1.0, y as f32 + t(c[1], c[2]))), (key(x, y + 1, false), (x as f32 + t(c[3], c[2]), y as f32 + 1.0)), (key(x, y, true), (x as f32, y as f32 + t(c[0], c[3])))];
        let mut add = |a: usize, b: usize| next.entry(e[a].0).or_default().push((e[b].0, e[a].1));
        match k { 1 => add(3, 0), 2 => add(0, 1), 3 => add(3, 1), 4 => add(1, 2), 5 => { add(3, 2); add(1, 0) } 6 => add(0, 2), 7 => add(3, 2), 8 => add(2, 3), 9 => add(2, 0), 10 => { add(0, 3); add(2, 1) } 11 => add(2, 1), 12 => add(1, 3), 13 => add(1, 0), 14 => add(0, 3), _ => {} } } }
    let mut out = vec![];
    while let Some((&s, _)) = next.iter().next() { let mut p = vec![]; let mut a = s; loop { let Some(v) = next.get_mut(&a) else { break }; let Some((b, q)) = v.pop() else { break }; if v.is_empty() { next.remove(&a); } p.push((q.0 + f.x0 as f32, q.1 + f.y0 as f32)); a = b; if a == s { break; } } if p.len() > 5 { out.push(p); } }
    out
}
pub fn area(p: &[P]) -> f32 { (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>() * 0.5 }

/// تنعيم وتبسيط مضلع مغلق.
pub fn tidy(p: &[P], o: &Opt, sig: f32) -> Vec<P> {
    // خطوات متساوية حتى التنعيم ما يتأثر بكثافة النقاط
    let mut q: Vec<[f32; 3]> = vec![]; for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); let l = (b.0 - a.0).hypot(b.1 - a.1); if l < 0.3 { continue; } q.push([a.0, a.1, 1.0]); if l > 1.6 { let k = l.ceil() as usize; for t in 1..k { let u = t as f32 / k as f32; q.push([a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u, 1.0]); } } }
    if q.len() < 4 { return p.to_vec(); }
    let mut s = super::ink::smooth(&q, true, sig); let k = s.iter().enumerate().max_by(|a, b| { let d = |p: &[f32; 3]| (p[0] - s[0][0]).hypot(p[1] - s[0][1]); d(a.1).total_cmp(&d(b.1)) }).map_or(0, |x| x.0);
    // القطر الأبعد نقطة ثابتة، والدايرة تبقى مغلقة
    s.rotate_left(k); let f = s[0]; s.push(f); let keep = super::ink::simplify(&s, 0.2 + 0.18 * o.smooth); keep[..keep.len() - 1].iter().map(|&i| (s[i][0], s[i][1])).collect()
}

/// أكبر كنتور من بكسلات حبر مليانة، بحافة أدق من بكسل.
pub fn blob(px: &[u32], cov: &[f32], w: usize, h: usize, o: &Opt) -> (Vec<P>, [f32; 4]) {
    let bb = px.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, i| { let (x, y) = ((*i as usize % w) as f32, (*i as usize / w) as f32); [b[0].min(x), b[1].min(y), b[2].max(x + 1.0), b[3].max(y + 1.0)] });
    let mut f = Field::new(bb, 3);
    for i in px { let (x, y) = ((*i as usize % w) as i32, (*i as usize / w) as i32); for dy in -1..=1 { for dx in -1..=1 { let (a, b) = (x + dx, y + dy); if a >= 0 && b >= 0 && a < w as i32 && b < h as i32 { let c = cov[b as usize * w + a as usize]; if c > f.at(a, b) { f.set(a, b, c); } } } } }
    // الفتحات تبقى مفتوحة (أسنان جوه لحية، لمعة جوه بؤبؤ)
    let soft = Opt { smooth: ((0.8 + 0.8 * o.smooth - 1.2) / 1.2).max(0.0), ..o.clone() }; (outline(&f, &soft, &|_| true).into_iter().max_by(|a, b| area(a).abs().total_cmp(&area(b).abs())).unwrap_or_default(), bb)
}

/// قناع مجموعة بكسلات ← كنتورات خارجية وفتحات. `hole(منطقة الفتحة)` = صحيح إذا الفتحة خلفية حقيقية (تبقى مفتوحة).
pub fn outline(f: &Field, o: &Opt, keep_hole: &dyn Fn(P) -> bool) -> Vec<Vec<P>> {
    let all = contours(f); if all.is_empty() { return vec![]; }
    let sg = all.iter().map(|p| area(p)).fold(0.0f32, |a, b| if b.abs() > a.abs() { b } else { a }).signum(); let sig = 1.2 + 1.2 * o.smooth;
    let (mut out, mut holes) = (vec![], vec![]); for p in all { let a = area(&p) * sg; if a > 3.0 { out.push(tidy(&p, o, sig)); } else if a < -6.0 { let n = p.len(); let q = { let (a, b) = (p[0], p[1.min(n - 1)]); let d = (b.0 - a.0, b.1 - a.1); let l = d.0.hypot(d.1).max(1e-3); let mut r = ((a.0 + b.0) * 0.5 - d.1 / l * 1.5, (a.1 + b.1) * 0.5 + d.0 / l * 1.5); if !crate::geom::point_in_polygon(r.0, r.1, &p) { r = ((a.0 + b.0) * 0.5 + d.1 / l * 1.5, (a.1 + b.1) * 0.5 - d.0 / l * 1.5); } r }; if keep_hole(q) { holes.push(tidy(&p, o, sig)); } } }
    // فتحة حقيقية: جسر بعرض صفر يخلي المضلع واحد
    for hole in holes { let Some(k) = out.iter().position(|p| crate::geom::point_in_polygon(hole[0].0, hole[0].1, p)) else { continue }; let p = &mut out[k]; let mut best = (f32::MAX, 0, 0); for (i, a) in p.iter().enumerate() { for (j, b) in hole.iter().enumerate() { let d = (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2); if d < best.0 { best = (d, i, j); } } }
        let mut ring: Vec<P> = (0..=hole.len()).map(|t| hole[(best.2 + t) % hole.len()]).collect(); if (area(&ring) > 0.0) == (area(p) > 0.0) { ring.reverse(); } let a = p[best.1]; ring.push(a); let at = best.1 + 1; p.splice(at..at, ring); }
    out
}
