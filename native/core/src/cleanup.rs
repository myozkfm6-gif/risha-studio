//! تنظيف الرسومات الممسوحة: صورة رسم بالقلم → خطوط فكتور نظيفة.
//! 1) عتبة الحبر الغامق. 2) تنحيف Zhang-Suen لخط المنتصف. 3) تحويل مسافة لعرض الخط.
//! 4) تتبّع المسارات من الأطراف والتقاطعات. 5) تبسيط.

/// يرجّع مسارات خط المنتصف (بإحداثيات البكسل) مع عرض كل مسار.
pub fn centerlines(ink: &[bool], w: usize, h: usize, min_len: f32) -> Vec<(Vec<(f32, f32)>, f32)> {
    let dist = distance(ink, w, h);
    let mut sk: Vec<bool> = ink.to_vec();
    thin(&mut sk, w, h);
    let at = |x: i64, y: i64, m: &Vec<bool>| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && m[y as usize * w + x as usize];
    const N8: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let deg = |x: i64, y: i64, m: &Vec<bool>| N8.iter().filter(|(dx, dy)| at(x + dx, y + dy, m)).count();
    let mut used = vec![false; w * h];
    let mut out = vec![];
    let mut walk = |sx: i64, sy: i64, sk: &Vec<bool>, used: &mut Vec<bool>, out: &mut Vec<(Vec<(f32, f32)>, f32)>| {
        loop {
            // نبدي مسار جديد من هالنقطة لأي جار ما مستخدم
            let mut path = vec![(sx, sy)];
            used[sy as usize * w + sx as usize] = true;
            let (mut cx, mut cy) = (sx, sy);
            loop {
                let next = N8.iter().map(|(dx, dy)| (cx + dx, cy + dy)).find(|&(nx, ny)| at(nx, ny, sk) && !used[ny as usize * w + nx as usize]);
                let Some((nx, ny)) = next else { break };
                used[ny as usize * w + nx as usize] = true;
                path.push((nx, ny)); cx = nx; cy = ny;
                if deg(cx, cy, sk) > 2 { break; }
            }
            if path.len() < 2 { break; }
            let len = path.len() as f32;
            if len >= min_len {
                let wsum: f32 = path.iter().map(|&(x, y)| dist[y as usize * w + x as usize]).sum();
                let width = (2.0 * wsum / len).max(1.0);
                let pts: Vec<(f32, f32)> = path.iter().map(|&(x, y)| (x as f32 + 0.5, y as f32 + 0.5)).collect();
                out.push((simplify(&pts, 0.8), width));
            }
            if !N8.iter().any(|(dx, dy)| at(sx + dx, sy + dy, sk) && !used[((sy + dy) as usize) * w + (sx + dx) as usize]) { break; }
        }
    };
    // الأطراف والتقاطعات أول، بعدين الحلقات المسكّرة
    for pass in 0..2 {
        for y in 0..h as i64 { for x in 0..w as i64 {
            if !sk[y as usize * w + x as usize] { continue; }
            let d = deg(x, y, &sk);
            let start = if pass == 0 { d == 1 || d > 2 } else { true };
            if start && N8.iter().any(|(dx, dy)| at(x + dx, y + dy, &sk) && !used[((y + dy) as usize) * w + (x + dx) as usize]) {
                walk(x, y, &sk, &mut used, &mut out);
            }
        } }
    }
    out
}

/// تنحيف Zhang-Suen.
fn thin(m: &mut [bool], w: usize, h: usize) {
    let g = |m: &[bool], x: usize, y: usize| m[y * w + x] as u8;
    loop {
        let mut changed = false;
        for step in 0..2 {
            let mut del = vec![];
            for y in 1..h.saturating_sub(1) { for x in 1..w.saturating_sub(1) {
                if !m[y * w + x] { continue; }
                let p = [g(m, x, y - 1), g(m, x + 1, y - 1), g(m, x + 1, y), g(m, x + 1, y + 1), g(m, x, y + 1), g(m, x - 1, y + 1), g(m, x - 1, y), g(m, x - 1, y - 1)];
                let b: u8 = p.iter().sum();
                if !(2..=6).contains(&b) { continue; }
                let a = (0..8).filter(|&i| p[i] == 0 && p[(i + 1) % 8] == 1).count();
                if a != 1 { continue; }
                let ok = if step == 0 { p[0] * p[2] * p[4] == 0 && p[2] * p[4] * p[6] == 0 } else { p[0] * p[2] * p[6] == 0 && p[0] * p[4] * p[6] == 0 };
                if ok { del.push(y * w + x); }
            } }
            if !del.is_empty() { changed = true; for i in del { m[i] = false; } }
        }
        if !changed { break; }
    }
}

/// تحويل مسافة تقريبي (chamfer 3-4): بعد كل بكسل حبر عن أقرب خلفية.
fn distance(ink: &[bool], w: usize, h: usize) -> Vec<f32> {
    let big = 1e6f32;
    let mut d: Vec<f32> = ink.iter().map(|&v| if v { big } else { 0.0 }).collect();
    for y in 0..h { for x in 0..w { let i = y * w + x; if d[i] == 0.0 { continue; }
        let mut v = d[i];
        if x > 0 { v = v.min(d[i - 1] + 1.0); }
        if y > 0 { v = v.min(d[i - w] + 1.0); if x > 0 { v = v.min(d[i - w - 1] + 1.4142); } if x + 1 < w { v = v.min(d[i - w + 1] + 1.4142); } }
        if x == 0 || y == 0 { v = v.min(1.0); }
        d[i] = v; } }
    for y in (0..h).rev() { for x in (0..w).rev() { let i = y * w + x; if d[i] == 0.0 { continue; }
        let mut v = d[i];
        if x + 1 < w { v = v.min(d[i + 1] + 1.0); }
        if y + 1 < h { v = v.min(d[i + w] + 1.0); if x + 1 < w { v = v.min(d[i + w + 1] + 1.4142); } if x > 0 { v = v.min(d[i + w - 1] + 1.4142); } }
        if x + 1 == w || y + 1 == h { v = v.min(1.0); }
        d[i] = v; } }
    d
}

/// Ramer–Douglas–Peucker.
fn simplify(p: &[(f32, f32)], eps: f32) -> Vec<(f32, f32)> {
    if p.len() < 3 { return p.to_vec(); }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (mut idx, mut md) = (0, 0.0f32);
    for (i, q) in p.iter().enumerate().skip(1).take(p.len() - 2) {
        let d = ((q.0 - a.0) * dy - (q.1 - a.1) * dx).abs() / l;
        if d > md { md = d; idx = i; }
    }
    if md > eps { let mut l1 = simplify(&p[..=idx], eps); let l2 = simplify(&p[idx..], eps); l1.pop(); l1.extend(l2); l1 } else { vec![a, b] }
}
