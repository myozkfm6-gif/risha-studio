//! من الورقة للحركة: صورة رسمة ← قصها من الورقة ← مفاصلها ← شبكة مربوطة بعظام تمشي وترقص.
//! ماكو نموذج ذكاء ولا نت: ضوء الورقة، خطوط القلم، وشكل الظل بس.
use crate::geom::Affine;
use crate::model::*;
use crate::raster::Rgba;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

type P = (f32, f32);
/// أسماء المفاصل بترتيبها. اليسار = يمين الصورة (يسار الشخصية وهي تباوع علينا).
pub const JOINTS: [&str; 15] = ["head", "neck", "hip", "shoulder_l", "elbow_l", "hand_l", "shoulder_r", "elbow_r", "hand_r", "thigh_l", "knee_l", "foot_l", "thigh_r", "knee_r", "foot_r"];

pub struct Cut { pub img: Rgba, pub joints: Vec<P>, /// 0..1
    pub sure: f32 }

struct Grid { w: usize, h: usize, v: Vec<bool> }
impl Grid {
    fn at(&self, x: i32, y: i32) -> bool { x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.v[y as usize * self.w + x as usize] }
    /// بُعد كل خلية عن أقرب خلية `on` (تقريب 3-4).
    fn dist(&self, on: bool) -> Vec<f32> {
        let (w, h) = (self.w, self.h); let mut d: Vec<f32> = self.v.iter().map(|v| if *v == on { 0.0 } else { 1e9 }).collect();
        let mut pass = |fwd: bool| { for i in 0..w * h {
            let i = if fwd { i } else { w * h - 1 - i }; let (x, y) = ((i % w) as i32, (i / w) as i32); let s = if fwd { -1 } else { 1 };
            for (dx, dy, c) in [(s, 0, 1.0), (0, s, 1.0), (s, s, 1.414), (-s, s, 1.414)] { let (a, b) = (x + dx, y + dy);
                // برا الصورة ورقة: القطعة الملزوگة بالحافة سمكها يخلص عندها
                let v = if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { if on { 1e9 } else { 0.0 } } else { d[b as usize * w + a as usize] };
                if v + c < d[i] { d[i] = v + c; } }
        } };
        pass(true); pass(false); d
    }
}

fn shrink(img: &Rgba, max: usize) -> (usize, usize, Vec<[f32; 3]>) {
    let (iw, ih) = (img.w as usize, img.h as usize); let k = (iw.max(ih) as f32 / max as f32).max(1.0);
    let (w, h) = (((iw as f32 / k) as usize).max(1), ((ih as f32 / k) as usize).max(1)); let mut out = vec![[0.0f32; 3]; w * h];
    for y in 0..h { for x in 0..w {
        let (x0, x1) = ((x as f32 * k) as usize, (((x + 1) as f32 * k) as usize).clamp((x as f32 * k) as usize + 1, iw)); let (y0, y1) = ((y as f32 * k) as usize, (((y + 1) as f32 * k) as usize).clamp((y as f32 * k) as usize + 1, ih));
        let mut s = [0.0f32; 3]; let mut n = 0.0;
        for yy in y0..y1 { for xx in x0..x1 { let i = (yy * iw + xx) * 4; let a = img.px[i + 3] as f32 / 255.0; for c in 0..3 { s[c] += img.px[i + c] as f32 * a + 255.0 * (1.0 - a); } n += 1.0; } }
        out[y * w + x] = s.map(|v| v / n);
    } }
    (w, h, out)
}

/// ضوء الورقة بكل مكان: متوسط محلي للبكسلات الي تشبه الورقة (الظل وميلان الضوه ينشالون).
fn paper(p: &[[f32; 3]], w: usize, h: usize) -> Vec<[f32; 3]> {
    let lum = |c: &[f32; 3]| (c[0] + c[1] + c[2]) / 3.0;
    let mut bg = p.to_vec(); let r = (w.max(h) / 7).max(4);
    let mut use_px: Vec<bool> = vec![true; w * h];
    for round in 0..4 {
        let mut sat = vec![[0.0f64; 4]; (w + 1) * (h + 1)];
        for y in 0..h { let mut row = [0.0f64; 4]; for x in 0..w { let i = y * w + x; if use_px[i] { for c in 0..3 { row[c] += p[i][c] as f64; } row[3] += 1.0; } for c in 0..4 { sat[(y + 1) * (w + 1) + x + 1][c] = sat[y * (w + 1) + x + 1][c] + row[c]; } } }
        for y in 0..h { for x in 0..w {
            let mut rr = r; let mut o = [0.0f64; 4];
            // جوه منطقة ملونة كبيرة: نوسع لحد ما نشوف ورقة
            for _ in 0..4 { let (x0, x1, y0, y1) = (x.saturating_sub(rr), (x + rr + 1).min(w), y.saturating_sub(rr), (y + rr + 1).min(h));
                for c in 0..4 { o[c] = sat[y1 * (w + 1) + x1][c] - sat[y0 * (w + 1) + x1][c] - sat[y1 * (w + 1) + x0][c] + sat[y0 * (w + 1) + x0][c]; }
                if o[3] > ((x1 - x0) * (y1 - y0)) as f64 * 0.2 { break; } rr *= 2; }
            if o[3] > 0.0 { bg[y * w + x] = [0, 1, 2].map(|c| (o[c] / o[3]) as f32); }
        } }
        if round < 3 { for i in 0..w * h { let d = lum(&p[i]) - lum(&bg[i]); let far = (0..3).map(|c| ((p[i][c] - bg[i][c]) - d).abs()).fold(0.0, f32::max); use_px[i] = d > -7.0 && far < 12.0; } }
    }
    bg
}

fn biggest(v: &[bool], w: usize, h: usize) -> Vec<bool> {
    let mut id = vec![0u32; w * h]; let mut best = (0usize, 0u32); let mut n = 0; let mut q = vec![];
    for s in 0..w * h { if !v[s] || id[s] != 0 { continue; } n += 1; id[s] = n; q.push(s); let mut c = 0;
        while let Some(i) = q.pop() { c += 1; let (x, y) = ((i % w) as i32, (i / w) as i32);
            for dy in -1..=1 { for dx in -1..=1 { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if v[j] && id[j] == 0 { id[j] = n; q.push(j); } } } }
        if c > best.0 { best = (c, n); } }
    id.iter().map(|i| *i != 0 && *i == best.1).collect()
}

/// ظل الرسمة: كلشي جوه خطوط القلم.
fn silhouette(p: &[[f32; 3]], bg: &[[f32; 3]], w: usize, h: usize) -> Option<Vec<bool>> {
    let diff: Vec<f32> = p.iter().zip(bg).map(|(a, b)| (0..3).map(|c| (b[c] - a[c]).max((a[c] - b[c]) * 0.7)).fold(0.0, f32::max)).collect();
    // خشونة الورقة: نص البكسلات الهادية تحددها
    let mut s: Vec<f32> = diff.iter().step_by(7).copied().collect(); s.sort_by(f32::total_cmp);
    let thr = (s[s.len() / 2] * 3.2).clamp(16.0, 46.0);
    // حافة ظل مو خط: خط القلم أغمگ من الي حواليه من الجهتين، والتلوين إله لون. الظل لا هذا ولا هذا
    let lum: Vec<f32> = p.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).collect(); let r = (w.max(h) as f32 * 0.016).max(3.0) as usize;
    let slide = |v: &[f32], max: bool| -> Vec<f32> { let pick = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) }; let mut t = v.to_vec();
        for y in 0..h { for x in 0..w { let mut m = v[y * w + x]; for k in x.saturating_sub(r)..(x + r + 1).min(w) { m = pick(m, v[y * w + k]); } t[y * w + x] = m; } } let mut o = t.clone();
        for y in 0..h { for x in 0..w { let mut m = t[y * w + x]; for k in y.saturating_sub(r)..(y + r + 1).min(h) { m = pick(m, t[k * w + x]); } o[y * w + x] = m; } } o };
    let close = slide(&slide(&lum, true), false);
    let ink = Grid { w, h, v: (0..w * h).map(|i| { let (a, b) = (p[i], bg[i]); let l = lum[i] / ((b[0] + b[1] + b[2]) / 3.0).max(30.0); let tint = (0..3).map(|c| (a[c] - b[c] * l).abs()).fold(0.0, f32::max);
        diff[i] > thr && (close[i] - lum[i] > thr * 0.6 || tint > 16.0 || l < 0.5) }).collect() };
    // قطعة كلها باهتة (كسرة ورق، وسخ) بنص رسمة خطها قوي: مو منها
    let ink = { let mut all: Vec<f32> = (0..w * h).filter(|&i| ink.v[i]).map(|i| diff[i]).collect(); all.sort_by(f32::total_cmp); let need = all.get(all.len() * 9 / 10).copied().unwrap_or(0.0) * 0.42;
        let mut seen = vec![false; w * h]; let mut v = ink.v.clone();
        for s in 0..w * h { if !ink.v[s] || seen[s] { continue; } let mut part = vec![s]; seen[s] = true; let mut k = 0; let mut peak = 0.0f32;
            while k < part.len() { let i = part[k]; k += 1; peak = peak.max(diff[i]); let (x, y) = ((i % w) as i32, (i / w) as i32); for dy in -1..=1 { for dx in -1..=1 { if ink.at(x + dx, y + dy) { let j = (y + dy) as usize * w + (x + dx) as usize; if !seen[j] { seen[j] = true; part.push(j); } } } } }
            if peak < need { for i in part { v[i] = false; } } }
        Grid { w, h, v } };
    let gap = (w.max(h) as f32 * 0.011).max(2.0); let d = ink.dist(true);
    let mut out = vec![false; w * h]; let mut q = vec![];
    for i in (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])) { if d[i] > gap && !out[i] { out[i] = true; q.push(i); } }
    if q.is_empty() { return None; }
    while let Some(i) = q.pop() { let (x, y) = (i % w, i / w); for (a, b) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] { if a < w && b < h { let j = b * w + a; if !out[j] && d[j] > gap { out[j] = true; q.push(j); } } } }
    let back = Grid { w, h, v: out }.dist(true);
    let body: Vec<bool> = (0..w * h).map(|i| back[i] > gap + 0.5 || ink.v[i]).collect();
    // الخط الرفيع (إيد عود) ما ينقطع عن الجسم: نوصل القريب، وناخذ أكبر قطعة
    let wide = Grid { w, h, v: body.clone() }.dist(true); let joined: Vec<bool> = wide.iter().map(|d| *d <= gap * 0.5).collect();
    let keep = biggest(&joined, w, h); let m: Vec<bool> = body.iter().zip(&keep).map(|(a, b)| *a && *b).collect();
    let n = m.iter().filter(|x| **x).count(); (n > w * h / 200 && n < w * h * 97 / 100).then_some(m)
}

/// أقصر طريق جوه الظل من مصادر، والكلفة أقل بنص الطرف (الطريق يمشي بالوسط).
fn flood(m: &Grid, dt: &[f32], src: &[usize], mid: bool) -> (Vec<f32>, Vec<u32>) {
    let mut d = vec![f32::MAX; m.v.len()]; let mut from = vec![u32::MAX; m.v.len()]; let mut q = BinaryHeap::new();
    for &s in src { d[s] = 0.0; q.push((Reverse(0u32), s)); }
    while let Some((Reverse(k), i)) = q.pop() {
        if k as f32 / 64.0 > d[i] + 0.05 { continue; }
        let (x, y) = ((i % m.w) as i32, (i / m.w) as i32);
        for (dx, dy, c) in [(1, 0, 1.0), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.414), (-1, 1, 1.414), (1, -1, 1.414), (-1, -1, 1.414f32)] {
            if !m.at(x + dx, y + dy) { continue; }
            let j = (y + dy) as usize * m.w + (x + dx) as usize; let c = if mid { c * (1.0 + 6.0 / dt[j].max(0.7).min(8.0)) } else { c };
            if d[i] + c < d[j] - 1e-3 { d[j] = d[i] + c; from[j] = i as u32; q.push((Reverse((d[j] * 64.0) as u32), j)); }
        }
    }
    (d, from)
}

/// يلگي المفاصل من الظل: الراس فوگ، وأبعد أطراف يمين ويسار إيدين، والي جوه رجلين.
fn joints(m: &Grid) -> (Vec<P>, f32) {
    let (w, h) = (m.w, m.h); let pt = |i: usize| ((i % w) as f32, (i / w) as f32); let dt = m.dist(false);
    let on: Vec<usize> = (0..w * h).filter(|&i| m.v[i]).collect();
    let bb = on.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, &i| { let p = pt(i); [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)] });
    let tall = (bb[3] - bb[1]).max(4.0); let wide = (bb[2] - bb[0]).max(4.0);
    // نص الجسم: أسمن مكان قريب من النص
    let mean = on.iter().map(|&i| pt(i).0).sum::<f32>() / on.len() as f32;
    let c = *on.iter().max_by(|&&a, &&b| { let s = |i: usize| { let p = pt(i); let y = ((p.1 - bb[1]) / tall - 0.5) / 0.2; let x = (p.0 - mean) / (wide * 0.3); (dt[i].min(tall * 0.12) + 1.0) * (-0.5 * (y * y + x * x)).exp() }; s(a).total_cmp(&s(b)) }).unwrap();
    let cp = pt(c); let core = dt[c];
    let mut src = vec![c]; let mut tips = vec![];
    let (_, home) = flood(m, &dt, &[c], true);
    for _ in 0..14 {
        let (d, _) = flood(m, &dt, &src, false);
        let Some(&t) = on.iter().filter(|&&i| d[i] < f32::MAX).max_by(|&&a, &&b| d[a].total_cmp(&d[b])) else { break };
        if d[t] < tall * 0.075 { break; }
        tips.push((t, d[t])); let mut i = t; while i != c { src.push(i); let n = home[i]; if n == u32::MAX { break; } i = n as usize; }
    }
    let path = |t: usize| -> Vec<P> { let mut v = vec![pt(t)]; let mut i = t; while i != c && home[i] != u32::MAX { i = home[i] as usize; v.push(pt(i)); } v };
    let tdt = |p: P| dt[p.1 as usize * w + p.0 as usize];
    // الراس: أعلى نقطة فوگ الجسم مباشرة (مو ضفيرة ولا إيد مرفوعة)
    let up: Vec<usize> = on.iter().copied().filter(|&i| { let p = pt(i); p.1 < cp.1 - tall * 0.12 && (p.0 - cp.0).abs() < wide * 0.22 }).collect();
    let blob = up.iter().copied().max_by(|&a, &b| { let s = |i: usize| { let p = pt(i); dt[i].min(tall * 0.16) * (1.0 + (cp.1 - p.1) / tall) }; s(a).total_cmp(&s(b)) }).map(pt).unwrap_or((cp.0, bb[1] + tall * 0.15));
    let top = on.iter().map(|&i| pt(i)).filter(|p| (p.0 - blob.0).abs() < tdt(blob).max(3.0) * 0.5).map(|p| p.1).fold(blob.1, f32::min);
    let head = (blob.0, top);
    // الرگبة: أنحف مكان بين الراس والجسم
    let line = path((blob.1 as usize) * w + blob.0 as usize);
    let len = line.len().max(1); let neck = line.iter().enumerate().filter(|(k, p)| { let u = *k as f32 / len as f32; p.1 > blob.1 && u > 0.15 && u < 0.95 }).min_by(|a, b| tdt(*a.1).total_cmp(&tdt(*b.1))).map(|x| *x.1).filter(|p| tdt(*p) < tdt(blob) * 0.8)
        .unwrap_or((cp.0 + (blob.0 - cp.0) * 0.6, (blob.1 + (cp.1 - blob.1) * 0.45).max(top + tall * 0.12)));
    let neck = if (neck.1 - top) > tall * 0.45 { (neck.0, top + tall * 0.33) } else { neck };
    let mut sure = 1.0f32;
    let feet: Vec<usize> = tips.iter().map(|x| x.0).filter(|&t| pt(t).1 > cp.1 + tall * 0.18).collect();
    let low = |left: bool| -> Option<usize> { feet.iter().copied().filter(|&t| (pt(t).0 > cp.0) == left).max_by(|&a, &b| { let s = |t: usize| pt(t).1 + (pt(t).0 - cp.0).abs() * 0.15; s(a).total_cmp(&s(b)) }) };
    let (mut fl, mut fr) = (low(true), low(false));
    // الرجلين سوه على نفس الجهة: نقسمهم بينهم
    if fl.is_none() != fr.is_none() && feet.len() >= 2 { let mut v = feet.clone(); v.sort_by(|a, b| pt(*a).0.total_cmp(&pt(*b).0)); let deep = bb[3] - tall * 0.12; v.retain(|t| pt(*t).1 > deep); if v.len() >= 2 { fr = Some(v[0]); fl = Some(*v.last().unwrap()); } }
    let hips = { let y = [fl, fr].iter().flatten().map(|&t| { let v = path(t); v.iter().find(|p| tdt(**p) > core * 0.55 || p.1 < cp.1).map_or(cp.1 + tall * 0.1, |p| p.1) }).fold(f32::MAX, f32::min); if y == f32::MAX { cp.1 + tall * 0.12 } else { y.clamp(cp.1, bb[3] - tall * 0.12) } };
    // تنورة أو ثوب: تفرّع الرجلين يبين جوه، بس الورچ أعلى
    let hips = hips.min(neck.1 + (bb[3] - neck.1) * 0.58).max(cp.1.min(hips));
    let hands: Vec<usize> = tips.iter().map(|x| x.0).filter(|&t| { let p = pt(t); p.1 < hips + tall * 0.06 && (p.0 - cp.0).abs() > (core * 1.15).max(wide * 0.12) && !(p.1 < neck.1 && (p.0 - blob.0).abs() < tdt(blob) * 1.25) }).collect();
    // إيد: أبعد طرف بجهته، وطريقه ما يعبر بالراس
    let far = |left: bool| hands.iter().copied().filter(|&t| (pt(t).0 > cp.0) == left).filter(|&t| { let v = path(t); !v.iter().any(|p| (p.0 - blob.0).hypot(p.1 - blob.1) < tdt(blob) * 0.6) }).max_by(|&a, &b| { let s = |t: usize| (pt(t).0 - cp.0).abs() + 0.5 * path(t).len() as f32; s(a).total_cmp(&s(b)) });
    let (hl, hr) = (far(true), far(false));
    let at = |v: &[P], u: f32| v[((v.len() - 1) as f32 * u.clamp(0.0, 1.0)).round() as usize];
    let mirror = |p: P| (2.0 * cp.0 - p.0, p.1);
    let arm = |t: Option<usize>, side: f32| -> Option<[P; 3]> { t.map(|t| {
        let v = path(t); let shoulder_x = core * 0.72;
        let k = v.iter().position(|p| (p.0 - cp.0) * side < shoulder_x || tdt(*p) > core * 0.75).unwrap_or(v.len() - 1).max(2.min(v.len() - 1));
        // الكتف يبقى فوگ نص الجسم حتى لو الطريق نزل للنص
        let mut s = v[k]; s.1 = s.1.min(cp.1).max(neck.1); [s, at(&v[..=k], 0.5), v[0]] }) };
    let (al, ar) = (arm(hl, 1.0), arm(hr, -1.0));
    if al.is_none() || ar.is_none() { sure -= 0.25; }
    let made = |side: f32| [(cp.0 + side * core * 0.8, neck.1 + tall * 0.05), (cp.0 + side * core * 1.1, cp.1), (cp.0 + side * core * 1.2, cp.1 + tall * 0.12)];
    let al = al.or(ar.map(|a| a.map(mirror))).unwrap_or_else(|| made(1.0)); let ar = ar.or(hr.is_none().then(|| al.map(mirror))).unwrap_or_else(|| made(-1.0));
    let leg = |t: Option<usize>, side: f32| -> Option<[P; 3]> { t.map(|t| {
        let v = path(t); let k = v.iter().position(|p| p.1 <= hips + 1.0).unwrap_or(v.len() - 1).max(2.min(v.len() - 1));
        let ankle = v.iter().take(k).find(|p| p.1 < bb[3] - tall * 0.045).copied().unwrap_or(v[0]); let _ = side; [v[k], at(&v[..=k], 0.5), ankle] }) };
    let (ll, lr) = (leg(fl, 1.0), leg(fr, -1.0));
    if ll.is_none() || lr.is_none() { sure -= 0.35; }
    let stand = |side: f32| [(cp.0 + side * core * 0.4, hips), (cp.0 + side * core * 0.4, (hips + bb[3]) * 0.5), (cp.0 + side * core * 0.4, bb[3] - tall * 0.04)];
    let ll = ll.or(lr.map(|a| a.map(mirror))).unwrap_or_else(|| stand(1.0)); let lr = lr.unwrap_or_else(|| if fl.is_some() { ll.map(mirror) } else { stand(-1.0) });
    let hip = ((ll[0].0 + lr[0].0) * 0.5, hips);
    (vec![head, neck, hip, al[0], al[1], al[2], ar[0], ar[1], ar[2], ll[0], ll[1], ll[2], lr[0], lr[1], lr[2]], sure.clamp(0.1, 1.0))
}

/// يقص الرسمة من الورقة ويلگي مفاصلها (بإحداثيات الصورة المقصوصة).
pub fn scan(img: &Rgba) -> Result<Cut, String> {
    if (img.w as usize) < 24 || (img.h as usize) < 24 { return Err("الصورة صغيرة كلش".into()); }
    let clear = img.px.chunks_exact(4).filter(|p| p[3] < 20).count() * 4 > img.px.len() / 4 / 5;
    let (w, h, p) = shrink(img, 440); let bg = paper(&p, w, h);
    // صورة مقصوصة أصلاً (شفافة): الظل من شفافيتها
    let m = if clear { let (iw, ih) = (img.w as usize, img.h as usize); biggest(&(0..w * h).map(|i| { let (x, y) = ((i % w) * iw / w, (i / w) * ih / h); img.px[(y * iw + x) * 4 + 3] > 100 }).collect::<Vec<_>>(), w, h) }
        else { silhouette(&p, &bg, w, h).ok_or("ما گدرت أفصل الرسمة عن الورقة. صوّرها على ورقة فاتحة وبضوه زين وخلي حوالي الرسمة فراغ.")? };
    let g = Grid { w, h, v: m }; let (j, sure) = joints(&g);
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0); for i in 0..w * h { if g.v[i] { let (x, y) = (i % w, i / w); x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } }
    // الصورة النهائية: بحد 1200 نقطة، ورقتها تبيض وحافتها ناعمة
    let k = (img.w.max(img.h) as f32 / 1200.0).max(1.0); let (fw, fh) = ((img.w as f32 / k) as usize, (img.h as f32 / k) as usize);
    let (sx, sy) = (fw as f32 / w as f32, fh as f32 / h as f32); let pad = 4.0;
    let (cx0, cy0) = (((x0 as f32 * sx) - pad).max(0.0) as usize, ((y0 as f32 * sy) - pad).max(0.0) as usize);
    let (cw, ch) = (((((x1 + 1) as f32 * sx) + pad) as usize).min(fw) - cx0, ((((y1 + 1) as f32 * sy) + pad) as usize).min(fh) - cy0);
    let (bw, bh, big) = shrink(img, fw.max(fh)); let mut px = vec![0u8; cw * ch * 4];
    let bil = |x: f32, y: f32, f: &dyn Fn(usize) -> f32| { let (x, y) = ((x - 0.5).clamp(0.0, w as f32 - 1.001), (y - 0.5).clamp(0.0, h as f32 - 1.001)); let (i, j) = (x as usize, y as usize); let (u, v) = (x - i as f32, y - j as f32); let at = |a: usize, b: usize| f((j + b).min(h - 1) * w + (i + a).min(w - 1));
        (at(0, 0) * (1.0 - u) + at(1, 0) * u) * (1.0 - v) + (at(0, 1) * (1.0 - u) + at(1, 1) * u) * v };
    for y in 0..ch { for x in 0..cw {
        let (gx, gy) = ((x + cx0) as f32 + 0.5, (y + cy0) as f32 + 0.5); let (mx, my) = (gx / sx, gy / sy);
        let a = ((bil(mx, my, &|i| g.v[i] as u8 as f32) - 0.3) * 2.6).clamp(0.0, 1.0); if a <= 0.0 { continue; }
        let s = big[(y + cy0).min(bh - 1) * bw + (x + cx0).min(bw - 1)]; let o = (y * cw + x) * 4;
        for c in 0..3 { let b = if clear { 255.0 } else { bil(mx, my, &|i| bg[i][c]).max(40.0) }; px[o + c] = (s[c] / b * 252.0).clamp(0.0, 255.0) as u8; }
        px[o + 3] = (a * 255.0) as u8;
    } }
    let joints = j.iter().map(|p| ((p.0 + 0.5) * sx - cx0 as f32, (p.1 + 0.5) * sy - cy0 as f32)).collect();
    Ok(Cut { img: Rgba { w: cw as _, h: ch as _, px }, joints, sure })
}

/// يبني العظام ويربط الصورة بيها. `j` بإحداثيات الصورة (بعد ما المستخدم يصححها).
pub fn build(doc: &mut Document, asset: Id, img: &Rgba, j: &[P], name: &str) -> Result<serde_json::Value, String> {
    if j.len() != JOINTS.len() { return Err("المفاصل ناقصة".into()); }
    let (w, h) = (img.w as f32, img.h as f32); let k = (doc.width as f32 * 0.8 / w).min(doc.height as f32 * 0.86 / h);
    let (ox, oy) = (doc.width as f32 * 0.5 - w * k * 0.5, doc.height as f32 * 0.93 - h * k); let to = |p: P| (ox + p.0 * k, oy + p.1 * k);
    let s: Vec<P> = j.iter().map(|p| to(*p)).collect(); let tall = h * k;
    let root = doc.alloc(); let start = doc.bones.len();
    let mut world: Vec<(Id, Affine)> = vec![];
    let mut bone = |doc: &mut Document, id: Id, name: &str, parent: Option<Id>, a: P, b: P, color: u32| {
        let d = (b.0 - a.0, b.1 - a.1); let wm = Affine::trs(a.0, a.1, d.1.atan2(d.0), 1.0, 1.0);
        let pw = parent.and_then(|p| world.iter().find(|x| x.0 == p)).map(|x| x.1); let l = pw.and_then(|m| m.invert()).map_or(wm, |i| i.mul(&wm)); world.push((id, wm));
        doc.bones.push(Bone { id, name: name.into(), parent, x: l.tx, y: l.ty, rot: l.angle(), sx: 1.0, sy: 1.0, length: d.0.hypot(d.1).max(4.0), color, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
    };
    let mid = |a: P, b: P, u: f32| (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
    bone(doc, root, "الجذر", None, s[2], mid(s[2], s[1], 0.12), 0xFFFF8A1E);
    let sp = doc.alloc(); bone(doc, sp, "العمود", Some(root), mid(s[2], s[1], 0.12), s[1], 0xFFF43D4E);
    let hd = doc.alloc(); bone(doc, hd, "الرأس", Some(sp), s[1], s[0], 0xFF9B2C7A);
    for (n, i, c) in [("يسار", 3usize, 0xFF2EA8E6u32), ("يمين", 6, 0xFF2EA8E6)] { let (a, b) = (doc.alloc(), doc.alloc()); bone(doc, a, &format!("عضد {n}"), Some(sp), s[i], s[i + 1], c); bone(doc, b, &format!("ساعد {n}"), Some(a), s[i + 1], s[i + 2], c); }
    for (n, i, c) in [("يسار", 9usize, 0xFF5B124Fu32), ("يمين", 12, 0xFF5B124F)] { let (a, b, f) = (doc.alloc(), doc.alloc(), doc.alloc());
        bone(doc, a, &format!("فخذ {n}"), Some(root), s[i], s[i + 1], c); bone(doc, b, &format!("ساق {n}"), Some(a), s[i + 1], s[i + 2], c);
        let out = (if s[i + 2].0 >= s[2].0 { 1.0 } else { -1.0 }) * tall * 0.05; bone(doc, f, &format!("قدم {n}"), Some(b), s[i + 2], (s[i + 2].0 + out, s[i + 2].1 + tall * 0.02), c); }
    // الشبكة: كل نقطة تتبع العظام الأقرب بطريق جوه الرسمة (الإيد جنب الجسم ما تلزگ بيه)
    let (cols, rows) = { let q = 34.0 / w.max(h); (((w * q).ceil() as u32).max(6), ((h * q).ceil() as u32).max(6)) };
    let step = (w.max(h) / 150.0).max(1.0); let (gw, gh) = ((w / step) as usize + 1, (h / step) as usize + 1);
    let alpha = |x: f32, y: f32| { let (a, b) = ((x as usize).min(img.w as usize - 1), (y as usize).min(img.h as usize - 1)); img.px[(b * img.w as usize + a) * 4 + 3] > 60 };
    let g = Grid { w: gw, h: gh, v: (0..gw * gh).map(|i| { let (x, y) = ((i % gw) as f32 * step, (i / gw) as f32 * step); [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)].iter().any(|o| alpha(x + o.0 * step, y + o.1 * step)) }).collect() };
    let dt = g.dist(false);
    let snap = |p: P| -> Option<usize> { let (x, y) = ((p.0 / step) as i32, (p.1 / step) as i32); (0..18i32).find_map(|r| { let mut b: Option<(i32, usize)> = None; for dy in -r..=r { for dx in -r..=r { if dx.abs().max(dy.abs()) == r && g.at(x + dx, y + dy) { let e = dx * dx + dy * dy; if b.map_or(true, |b| e < b.0) { b = Some((e, (y + dy) as usize * gw + (x + dx) as usize)); } } } } b.map(|b| b.1) }) };
    // مقاطع العظام بإحداثيات الصورة، ونص سمك الطرف حتى الجسم السمين ما يخسر نقاطه للإيد
    let seg: Vec<(usize, P, P)> = { let q = |i: usize| j[i]; vec![(start + 1, q(2), q(1)), (start + 2, q(1), q(0)), (start + 3, q(3), q(4)), (start + 4, q(4), q(5)), (start + 5, q(6), q(7)), (start + 6, q(7), q(8)),
        (start + 7, q(9), q(10)), (start + 8, q(10), q(11)), (start + 9, q(11), mid(q(11), (q(11).0, h), 0.8)), (start + 10, q(12), q(13)), (start + 11, q(13), q(14)), (start + 12, q(14), mid(q(14), (q(14).0, h), 0.8))] };
    let fields: Vec<(usize, Vec<f32>)> = seg.iter().map(|(b, a, c)| {
        let n = ((c.0 - a.0).hypot(c.1 - a.1) / step).ceil().max(1.0) as usize; let src: Vec<usize> = (0..=n).filter_map(|i| snap(mid(*a, *c, i as f32 / n as f32))).collect();
        let thick = { let mut v: Vec<f32> = src.iter().map(|&i| dt[i]).collect(); v.sort_by(f32::total_cmp); v.get(v.len() / 2).copied().unwrap_or(1.0) };
        let (d, _) = flood(&g, &dt, &src, false); (*b, d.into_iter().map(|x| if x == f32::MAX { 1e6 } else { (x - thick * 0.55).max(0.0) }).collect()) }).collect();
    let mut rest = vec![]; let mut skin = vec![]; let near = Grid { w: gw, h: gh, v: g.v.clone() };
    for r in 0..=rows { for c in 0..=cols {
        let p = (w * c as f32 / cols as f32, h * r as f32 / rows as f32); let q = to(p); rest.push([q.0, q.1]);
        let i = snap(p).or_else(|| near.v.iter().position(|x| *x)).unwrap_or(0);
        let soft = (h / step) * 0.018 + 0.5;
        let mut d: Vec<(f32, usize)> = fields.iter().map(|(b, f)| (f[i], *b)).collect(); d.sort_by(|a, b| a.0.total_cmp(&b.0));
        let base = d[0].0; let mut w4: Vec<(f32, usize)> = d.iter().take(3).map(|x| ((-(x.0 - base) / soft).exp(), x.1)).filter(|x| x.0 > 0.02).collect();
        let t: f32 = w4.iter().map(|x| x.0).sum(); for x in &mut w4 { x.0 /= t; }
        let id = |n: usize| w4.get(n).map_or((0, 0.0), |x| (doc.bones[x.1].id, x.0));
        let mut s = SkinW::two(id(0).0, id(0).1, id(1).0, id(1).1); s.b2 = id(2).0; s.w2 = id(2).1; skin.push(s);
    } }
    let lid = doc.alloc(); let mut l = Layer::new_draw(lid, name); l.kind = LayerKind::Image; l.cells.clear();
    l.image = Some(ImagePart { asset, regions: vec![[0.0, 0.0, w, h]], region: 0, x: ox + w * k * 0.5, y: oy + h * k * 0.5, rot: 0.0, sx: k, sy: k, mesh: Some(ImageMesh { cols, rows, rigid: vec![0.0; rest.len()], rest, skin, us: vec![], vs: vec![] }) });
    doc.layers.push(l);
    Ok(serde_json::json!({"layer": lid, "root": root, "bones": doc.bones.len() - start}))
}
