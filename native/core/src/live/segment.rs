//! المناطق اللونية: البكسلات المستوية تتجمع بمكونات متصلة (التدرج الناعم يبقى منطقة وحدة)، وبكسلات الحواف تنوزع بنمو المناطق.
use super::*;
use std::collections::BinaryHeap;
use std::cmp::Reverse;

pub const NONE: u32 = u32::MAX;
pub const N8: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)];

#[derive(Clone, Debug, Default)]
pub struct Region { pub color: [f32; 3], pub area: usize, pub bb: [f32; 4], pub c: P }

pub struct Seg { /// لكل بكسل رقم منطقته (بكسلات الحبر هم موزعة على أقرب منطقة)
    pub lab: Vec<u32>, pub regions: Vec<Region>, /// تغطية الحبر 0..1
    pub ink: Vec<f32>, pub ink_color: [f32; 3], /// خطوط رفيعة ملونة (مو حبر): لون كل بكسل بيها
    pub tint: Vec<u32>, pub tints: Vec<[f32; 3]> }

fn root(p: &mut [u32], mut i: u32) -> u32 { while p[i as usize] != i { p[i as usize] = p[p[i as usize] as usize]; i = p[i as usize]; } i }

/// أكبر/أصغر قيمة بنافذة مربعة (van Herk).
pub fn slide(v: &[f32], w: usize, h: usize, r: usize, max: bool) -> Vec<f32> {
    let pick = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) }; let bad = if max { f32::MIN } else { f32::MAX };
    let line = |src: &dyn Fn(usize) -> f32, n: usize, out: &mut dyn FnMut(usize, f32)| {
        let k = 2 * r + 1; let m = n + 2 * r; let get = |i: usize| if i < r || i >= n + r { bad } else { src(i - r) };
        let mut g = vec![bad; m]; let mut f = vec![bad; m];
        for i in 0..m { g[i] = if i % k == 0 { get(i) } else { pick(g[i - 1], get(i)) }; }
        for i in (0..m).rev() { f[i] = if i + 1 == m || (i + 1) % k == 0 { get(i) } else { pick(f[i + 1], get(i)) }; }
        for i in 0..n { out(i, pick(f[i], g[i + k - 1])); }
    };
    let mut t = vec![0.0; w * h]; for y in 0..h { let row = &v[y * w..(y + 1) * w]; let o = &mut t[y * w..(y + 1) * w]; line(&|i| row[i], w, &mut |i, x| o[i] = x); }
    let mut o = vec![0.0; w * h]; for x in 0..w { line(&|i| t[i * w + x], h, &mut |i, q| o[i * w + x] = q); } o
}

pub fn segment(m: &Work, o: &Opt) -> Result<Seg, String> {
    let (w, h, n) = (m.w, m.h, m.w * m.h); let l = &m.lab;
    // الحافة: أكبر فرق لون بين الجيران المتقابلين
    let grad: Vec<f32> = (0..n).map(|i| { let (x, y) = (i % w, i / w); let g = |a: usize, b: usize| de(&l[a], &l[b]);
        let (x0, x1, y0, y1) = (if x > 0 { i - 1 } else { i }, if x + 1 < w { i + 1 } else { i }, if y > 0 { i - w } else { i }, if y + 1 < h { i + w } else { i });
        g(x0, i).max(g(x1, i)).max(g(y0, i)).max(g(y1, i)) }).collect();
    JOB.at(1, 0.2)?;
    let flat: Vec<bool> = grad.iter().map(|g| *g < o.color * 0.8).collect();
    let mut p: Vec<u32> = (0..n as u32).collect();
    for i in 0..n { if !flat[i] { continue; } for (ok, j) in [(i % w > 0, i.wrapping_sub(1)), (i >= w, i.wrapping_sub(w))] { if ok && flat[j] && de(&l[i], &l[j]) < o.color * 0.7 { let (a, b) = (root(&mut p, i as u32), root(&mut p, j as u32)); if a != b { p[a.max(b) as usize] = a.min(b); } } } }
    let mut id = vec![NONE; n]; let mut sum: Vec<([f64; 3], usize)> = vec![]; let mut of = std::collections::HashMap::new();
    for i in 0..n { if !flat[i] { continue; } let r = root(&mut p, i as u32); let k = *of.entry(r).or_insert_with(|| { sum.push(([0.0; 3], 0)); sum.len() as u32 - 1 }); id[i] = k; let s = &mut sum[k as usize]; for c in 0..3 { s.0[c] += l[i][c] as f64; } s.1 += 1; }
    drop(p); drop(of);
    let mean = |s: &([f64; 3], usize)| s.0.map(|v| (v / s.1.max(1) as f64) as f32);
    JOB.at(1, 0.5)?;
    // واد غامگ بين جارين أفتح = خط
    let r = ((w.max(h) as f32 * 0.009) as usize).max(4); let lum: Vec<f32> = l.iter().map(|c| c[0]).collect();
    let close = slide(&slide(&lum, w, h, r, true), w, h, r, false);
    let need = 22.0 - 16.0 * o.lines;
    // لون الحبر: الأغمگ بين الوديان
    let mut dark: Vec<f32> = (0..n).step_by(3).filter(|&i| close[i] - lum[i] > 25.0 && grad[i] < 14.0).map(|i| lum[i]).collect(); dark.sort_by(f32::total_cmp);
    let low = dark.get(dark.len() / 10).copied().unwrap_or(0.0);
    let (mut s, mut c) = ([0.0f64; 3], 0.0); for i in 0..n { if lum[i] < low + 3.0 && grad[i] < 14.0 && close[i] - lum[i] > 25.0 { for q in 0..3 { s[q] += l[i][q] as f64; } c += 1.0; } }
    let ink_color = if c > 0.0 && low < 42.0 { s.map(|v| (v / c) as f32) } else { [0.0, 0.0, 0.0] }; let has_ink = dark.len() > 12 && low < 42.0;
    // بذور التعبئة: مناطق مستوية مو حبر ومو واد رفيع
    let deep: Vec<f32> = { let mut v = vec![0.0f32; sum.len()]; for i in 0..n { if id[i] != NONE { v[id[i] as usize] += (close[i] - lum[i] > need) as u32 as f32; } } v };
    let bright: Vec<f32> = { let open = slide(&slide(&lum, w, h, 2, false), w, h, 2, true); let mut v = vec![0.0f32; sum.len()]; for i in 0..n { if id[i] != NONE { v[id[i] as usize] += (lum[i] - open[i] > 6.0) as u32 as f32; } } v };
    let min = (o.speck * n as f32 / 1e6).max(4.0);
    let thick: Vec<f32> = { let mask: Vec<bool> = (0..n).map(|i| id[i] != NONE).collect(); let d = super::ink::dist_label(&id, &mask, w, h); let mut v = vec![0.0f32; sum.len()]; for i in 0..n { if id[i] != NONE { let q = &mut v[id[i] as usize]; *q = q.max(d[i]); } } v };
    #[derive(Clone, Copy, PartialEq)] enum K { Fill, Ink, Drop }
    let kind: Vec<K> = sum.iter().enumerate().map(|(k, s)| { let c = mean(s); let a = s.1 as f32;
        if has_ink && de(&c, &ink_color) < 7.0 && c[0] < ink_color[0] + 7.0 { return if a > n as f32 * 0.12 { K::Fill } else { K::Ink }; }
        let valley = deep[k] / a > 0.6;
        let vivid = c[1].hypot(c[2]) > 45.0 && de(&c, &ink_color) > 35.0 && a >= min; // حرف أو خط ملون مو حبر
        if valley && thick[k] < 2.6 * m.k.max(1.0) { return if vivid && thick[k] >= 1.4 { K::Fill } else { K::Drop }; }
        // قمة رفيعة بين خطين هم مو منطقة إلا إذا إلها مساحة
        if a < min || thick[k] < 1.6 && a < min * 6.0 || bright[k] / a > 0.8 && a < min * 3.0 { K::Drop } else { K::Fill } }).collect();
    let mut regions = vec![]; let mut new = vec![NONE; sum.len()]; 
    for k in 0..sum.len() { match kind[k] { K::Fill => { new[k] = regions.len() as u32; regions.push(Region { color: mean(&sum[k]), ..Default::default() }); } _ => {} } }
    if regions.is_empty() { return Err("empty".into()); }
    let mut lb: Vec<u32> = id.iter().map(|k| if *k == NONE { NONE } else { new[*k as usize] }).collect(); drop(id);
    JOB.at(1, 0.7)?;
    // أقرب تعبئة لكل بكسل غير موزع (يحدد لون الجهة ويا الحبر)
    let near = spread(&lb, w, h);
    JOB.at(2, 0.1)?;
    // تغطية الحبر: وين البكسل بين لون التعبئة ولون الحبر
    let ink: Vec<f32> = (0..n).map(|i| { if !has_ink || lb[i] != NONE { return 0.0; } let f = regions[near[i] as usize].color; let d = [f[0] - ink_color[0], f[1] - ink_color[1], f[2] - ink_color[2]]; let q = d[0] * d[0] + d[1] * d[1] + d[2] * d[2]; if q < 16.0 { return 0.0; }
        let p = l[i]; let a = ((f[0] - p[0]) * d[0] + (f[1] - p[1]) * d[1] + (f[2] - p[2]) * d[2]) / q; let a = a.clamp(0.0, 1.0); // لون بعيد عن الخط الواصل بين التعبئة والحبر: هذا لون ثاني مو حبر
        let off = de(&p, &[f[0] - d[0] * a, f[1] - d[1] * a, f[2] - d[2] * a]); if off > 30.0 && off > de(&p, &ink_color) * 0.6 { 0.0 } else { a } }).collect();
    // خطوط رفيعة ملونة (رمادي على أبيض مثلاً): وديان بعيدة عن الحبر، ولونها من أغمگ ربع بيها
    let mut tint = vec![NONE; n]; let mut tints: Vec<[f32; 3]> = vec![];
    { let off: Vec<bool> = ink.iter().map(|a| *a < 0.5).collect(); let far = super::ink::dist(&off, w, h); let reach = 2.2 * m.k.max(1.0) + 1.0;
      let on: Vec<bool> = (0..n).map(|i| lb[i] == NONE && close[i] - lum[i] > need * 0.8 && far[i] > reach).collect(); let d = super::ink::dist(&on, w, h);
      for v in super::ink::comps(&on, w, h).1 { let mut b = [w, h, 0, 0]; let mut fat = 0.0f32; for i in &v { let (x, y) = (*i as usize % w, *i as usize / w); b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)]; fat = fat.max(d[*i as usize]); }
        let long = ((b[2] - b[0]) as f32).hypot((b[3] - b[1]) as f32); if long < fat * 5.0 + 4.0 || fat > r as f32 * 0.8 { continue; }
        let mut q: Vec<(f32, u32)> = v.iter().map(|i| (lum[*i as usize], *i)).collect(); q.sort_by(|a, b| a.0.total_cmp(&b.0)); let k = (q.len() / 4).max(1); let mut c = [0.0f32; 3]; for x in &q[..k] { for z in 0..3 { c[z] += l[x.1 as usize][z] / k as f32; } }
        for i in &v { tint[*i as usize] = tints.len() as u32; } tints.push(c); } }
    // نمو المناطق: الحافة بين لونين تروح للأقرب لوناً، والحبر آخر شي بالمسافة
    let mut q: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();
    let cost = |i: usize, r: &Region| -> u32 { if ink[i] > 0.5 { 5000 } else { (de(&l[i], &r.color) * 20.0) as u32 } };
    let mut push = |q: &mut BinaryHeap<Reverse<(u32, u32, u32)>>, lb: &[u32], i: usize, base: u32| { let (x, y) = ((i % w) as i32, (i / w) as i32); let me = lb[i]; for (dx, dy) in &N8[..4] { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if lb[j] == NONE { let c = cost(j, &regions[me as usize]); let c = if c >= 5000 { base.max(5000) + 1 } else { c }; q.push(Reverse((c, j as u32, me))); } } };
    for i in 0..n { if lb[i] != NONE { push(&mut q, &lb, i, 0); } }
    while let Some(Reverse((c, i, me))) = q.pop() { if lb[i as usize] != NONE { continue; } lb[i as usize] = me; push(&mut q, &lb, i as usize, c); }
    JOB.at(2, 0.6)?;
    merge(m, &mut lb, &mut regions, &ink, &tint, o);
    measure(&lb, &mut regions, w, &l[..], &ink, &tint);
    Ok(Seg { lab: lb, regions, ink, ink_color, tint, tints })
}

/// أقرب منطقة لكل بكسل (BFS).
pub fn spread(lb: &[u32], w: usize, h: usize) -> Vec<u32> {
    let mut o = lb.to_vec(); let mut q: std::collections::VecDeque<u32> = (0..lb.len()).filter(|&i| lb[i] != NONE).map(|i| i as u32).collect();
    while let Some(i) = q.pop_front() { let i = i as usize; let (x, y) = ((i % w) as i32, (i / w) as i32); for (dx, dy) in &N8[..4] { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if o[j] == NONE { o[j] = o[i]; q.push_back(j as u32); } } }
    o
}

pub fn measure(lb: &[u32], regions: &mut [Region], w: usize, l: &[[f32; 3]], ink: &[f32], tint: &[u32]) {
    // اللون من الوسيط مو المتوسط: لمعة أو ظل صغير جوه المنطقة ما يغير لونها
    let mut hist = vec![0u32; regions.len() * 3 * 128]; let bin = |c: usize, v: f32| if c == 0 { v * 1.27 } else { v * 0.6 + 64.0 }.clamp(0.0, 127.0) as usize; let clean = |i: usize| ink[i] == 0.0 && tint[i] == NONE;
    for r in regions.iter_mut() { r.area = 0; r.bb = [f32::MAX, f32::MAX, 0.0, 0.0]; r.c = (0.0, 0.0); }
    let mut c = vec![(0.0f64, 0.0f64); regions.len()];
    for (i, k) in lb.iter().enumerate() { if *k == NONE { continue; } let k = *k as usize; let (x, y) = ((i % w) as f32, (i / w) as f32); let r = &mut regions[k]; r.area += 1; c[k].0 += x as f64; c[k].1 += y as f64; r.bb = [r.bb[0].min(x), r.bb[1].min(y), r.bb[2].max(x + 1.0), r.bb[3].max(y + 1.0)]; if clean(i) { for q in 0..3 { hist[(k * 3 + q) * 128 + bin(q, l[i][q])] += 1; } } }
    let mid: Vec<Option<[i32; 3]>> = (0..regions.len()).map(|k| { let h = |q: usize| &hist[(k * 3 + q) * 128..(k * 3 + q + 1) * 128]; let n: u32 = h(0).iter().sum(); if (n as usize) < (regions[k].area / 10).clamp(1, 200) { return None; } Some([0, 1, 2].map(|q| { let mut t = 0; h(q).iter().position(|v| { t += v; t * 2 >= n }).unwrap_or(0) as i32 })) }).collect(); drop(hist);
    let mut s = vec![([0.0f64; 3], [0.0f64; 3]); regions.len()]; for (i, k) in lb.iter().enumerate() { if *k == NONE || !clean(i) { continue; } let k = *k as usize; if let Some(m) = mid[k] { for q in 0..3 { if (bin(q, l[i][q]) as i32 - m[q]).abs() <= 2 { s[k].0[q] += l[i][q] as f64; s[k].1[q] += 1.0; } } } }
    for (k, r) in regions.iter_mut().enumerate() { let a = r.area.max(1) as f64; r.c = ((c[k].0 / a) as f32, (c[k].1 / a) as f32); if s[k].1[0] > 0.0 { r.color = [0, 1, 2].map(|q| (s[k].0[q] / s[k].1[q].max(1.0)) as f32); } }
}

/// يدمج المتشابه الي حدّه المشترك بدون خط (بقايا ضغط JPG وتدرج انگطع).
fn merge(m: &Work, lb: &mut [u32], regions: &mut Vec<Region>, ink: &[f32], tint: &[u32], o: &Opt) {
    let (w, h) = (m.w, m.h);
    for _ in 0..3 {
        measure(lb, regions, w, &m.lab, ink, tint);
        let mut edge: std::collections::HashMap<(u32, u32), (u32, u32)> = Default::default();
        for i in 0..w * h { for (ok, j) in [(i % w + 1 < w, i + 1), (i / w + 1 < h, i + w)] { if ok && lb[i] != lb[j] { let e = edge.entry((lb[i].min(lb[j]), lb[i].max(lb[j]))).or_default(); e.0 += 1; if ink[i].max(ink[j]) < 0.35 && tint[i] == NONE && tint[j] == NONE { e.1 += 1; } } } }
        let mut p: Vec<u32> = (0..regions.len() as u32).collect(); let mut did = false; let min = (o.speck * (w * h) as f32 / 1e6) as usize * 5;
        let mut es: Vec<_> = edge.into_iter().collect(); es.sort();
        for ((a, b), (all, open)) in es { let d = de(&regions[a as usize].color, &regions[b as usize].color); let small = regions[a as usize].area.min(regions[b as usize].area);
            if open * 2 > all && (d < o.color * 0.9 || small < min && d < o.color * 2.2) { let (x, y) = (root(&mut p, a), root(&mut p, b)); if x != y { p[x.max(y) as usize] = x.min(y); did = true; } } }
        if !did { break; }
        let mut new = vec![NONE; regions.len()]; let mut out = vec![]; for k in 0..regions.len() { let r = root(&mut p, k as u32) as usize; if new[r] == NONE { new[r] = out.len() as u32; out.push(regions[r].clone()); } new[k] = new[r]; }
        for v in lb.iter_mut() { *v = new[*v as usize]; } *regions = out;
    }
}
