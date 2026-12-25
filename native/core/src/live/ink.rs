//! الحبر: خطوط (مركز وسمك أدق من بكسل)، أشكال سودة مليانة (بؤبؤ، حاجب)، ونقاط.
use super::*;
use super::segment::{Seg, NONE, N8};

#[derive(Clone, Debug)]
pub struct Line { /// (x، y، السمك)
    pub pts: Vec<[f32; 3]>, pub closed: bool, /// منطقة اليسار واليمين عند كل نقطة
    pub sides: Vec<(u32, u32)>, pub color: Option<[f32; 3]>, /// كل طرف: حر (خط مفتوح) أو واصل بخط ثاني
    pub free: (bool, bool) }
impl Line { pub fn len(&self) -> f32 { self.pts.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum() }
    pub fn mid(&self) -> P { let n = self.pts.len().max(1) as f32; let s = self.pts.iter().fold((0.0, 0.0), |s, p| (s.0 + p[0], s.1 + p[1])); (s.0 / n, s.1 / n) }
    pub fn bb(&self) -> [f32; 4] { self.pts.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]) }
    pub fn width(&self) -> f32 { let mut v: Vec<f32> = self.pts.iter().map(|p| p[2]).collect(); v.sort_by(f32::total_cmp); v.get(v.len() / 2).copied().unwrap_or(1.0) } }
#[derive(Clone, Debug)]
pub struct Blob { pub poly: Vec<P>, pub area: f32, pub c: P, pub bb: [f32; 4], /// المنطقة الي تحيطه أكثر
    pub on: u32, pub mask: Vec<u32> }
#[derive(Clone, Debug)]
pub struct Dot { pub c: P, pub r: f32, pub on: u32 }
#[derive(Default)]
pub struct Ink { pub lines: Vec<Line>, pub blobs: Vec<Blob>, pub dots: Vec<Dot>, pub width: f32 }

/// بُعد كل بكسل عن أقرب بكسل برا مجموعته.
pub fn dist_label(id: &[u32], on: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = on.iter().map(|v| if *v { 1e9 } else { 0.0 }).collect();
    let mut pass = |fwd: bool| for i in 0..w * h { let i = if fwd { i } else { w * h - 1 - i }; if !on[i] { continue; } let (x, y) = ((i % w) as i32, (i / w) as i32); let s = if fwd { -1 } else { 1 };
        for (dx, dy, c) in [(s, 0, 1.0f32), (0, s, 1.0), (s, s, 1.414), (-s, s, 1.414)] { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; let v = if on[j] && id[j] == id[i] { d[j] + c } else { c }; if v < d[i] { d[i] = v; } } };
    pass(true); pass(false); d
}
pub fn dist(on: &[bool], w: usize, h: usize) -> Vec<f32> { let id = vec![0u32; w * h]; dist_label(&id, on, w, h) }

/// مكونات متصلة (8 جهات): رقم كل بكسل وعددها.
pub fn comps(on: &[bool], w: usize, h: usize) -> (Vec<u32>, Vec<Vec<u32>>) {
    let mut id = vec![NONE; w * h]; let mut all = vec![];
    for s in 0..w * h { if !on[s] || id[s] != NONE { continue; } let k = all.len() as u32; id[s] = k; let mut v = vec![s as u32]; let mut at = 0;
        while at < v.len() { let i = v[at] as usize; at += 1; let (x, y) = ((i % w) as i32, (i / w) as i32); for (dx, dy) in N8 { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if on[j] && id[j] == NONE { id[j] = k; v.push(j as u32); } } }
        all.push(v); }
    (id, all)
}

/// تنحيف Zhang–Suen لحد خط بعرض بكسل.
pub fn thin(on: &mut [bool], w: usize, h: usize) {
    for x in 0..w { on[x] = false; on[(h - 1) * w + x] = false; } for y in 0..h { on[y * w] = false; on[y * w + w - 1] = false; }
    let ring = |on: &[bool], i: usize| -> [bool; 8] { [on[i - w], on[i - w + 1], on[i + 1], on[i + w + 1], on[i + w], on[i + w - 1], on[i - 1], on[i - w - 1]] };
    let mut act: Vec<usize> = (0..w * h).filter(|&i| on[i]).collect();
    loop { let mut gone = 0;
        for step in 0..2 { let del: Vec<usize> = act.iter().copied().filter(|&i| { if !on[i] { return false; } let p = ring(on, i); let b = p.iter().filter(|x| **x).count(); if !(2..=6).contains(&b) { return false; }
                if (0..8).filter(|&k| !p[k] && p[(k + 1) % 8]).count() != 1 { return false; }
                if step == 0 { !(p[0] && p[2] && p[4]) && !(p[2] && p[4] && p[6]) } else { !(p[0] && p[2] && p[6]) && !(p[0] && p[4] && p[6]) } }).collect();
            gone += del.len(); for i in del { on[i] = false; } }
        act.retain(|&i| on[i]); if gone == 0 { break; } }
    // زوايا الدرج: بكسل زايد حذفه ما يگطع شي
    for i in act { if !on[i] { continue; } let p = ring(on, i); for k in [0, 2, 4, 6] { if p[k] && p[(k + 2) % 8] && !p[(k + 5) % 8] && !p[(k + 4) % 8] && !p[(k + 6) % 8] { on[i] = false; break; } } }
}

fn bil(f: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x, y) = (x.clamp(0.0, w as f32 - 1.001), y.clamp(0.0, h as f32 - 1.001)); let (a, b) = (x as usize, y as usize); let (u, v) = (x - a as f32, y - b as f32); let i = b * w + a;
    (f[i] * (1.0 - u) + f[i + 1] * u) * (1.0 - v) + (f[i + w] * (1.0 - u) + f[i + w + 1] * u) * v
}

struct Raw { px: Vec<usize>, ends: [usize; 2] }

/// مسارات الهيكل العظمي للخط: نقاط بين عقد (تقاطع أو طرف). الحلقة طرفيها NONE.
fn trace(on: &[bool], w: usize) -> (Vec<Raw>, Vec<(P, usize)>) {
    let ns = |i: usize| N8.iter().map(move |(dx, dy)| (i as i64 + *dx as i64 + *dy as i64 * w as i64) as usize).filter(|j| on[*j]).collect::<Vec<_>>();
    let sk: Vec<usize> = (0..on.len()).filter(|&i| on[i]).collect(); let mut node = std::collections::HashMap::new(); let mut nodes: Vec<(P, usize)> = vec![];
    let deg: std::collections::HashMap<usize, usize> = sk.iter().map(|&i| (i, ns(i).len())).collect();
    for &i in &sk { if deg[&i] == 2 || node.contains_key(&i) { continue; } let k = nodes.len(); let mut v = vec![i]; node.insert(i, k); let mut at = 0; if deg[&i] > 2 { while at < v.len() { for j in ns(v[at]) { if deg[&j] > 2 && !node.contains_key(&j) { node.insert(j, k); v.push(j); } } at += 1; } }
        let c = v.iter().fold((0.0, 0.0), |s, i| (s.0 + (i % w) as f32, s.1 + (i / w) as f32)); nodes.push(((c.0 / v.len() as f32, c.1 / v.len() as f32), v.len())); }
    let mut used = std::collections::HashSet::new(); let mut out = vec![];
    let mut starts: Vec<usize> = node.keys().copied().collect(); starts.sort();
    for s in starts { for f in ns(s) { if node.get(&f) == node.get(&s) { continue; }
        if let Some(e) = node.get(&f) { if s < f { out.push(Raw { px: vec![s, f], ends: [node[&s], *e] }); } continue; }
        if used.contains(&f) { continue; }
        let (mut a, mut b) = (s, f); let mut px = vec![s, f]; used.insert(f);
        let end = loop { let nx = ns(b); let Some(c) = nx.iter().copied().find(|c| *c != a && node.contains_key(c) && (node[c] != node[&s] || px.len() > 3)).or_else(|| nx.iter().copied().find(|c| *c != a && !used.contains(c) && !node.contains_key(c))) else { break NONE as usize }; a = b; b = c; px.push(c); if let Some(e) = node.get(&c) { break *e; } used.insert(c); };
        out.push(Raw { px, ends: [node[&s], end] }); } }
    for &s in &sk { if used.contains(&s) || node.contains_key(&s) { continue; } let mut px = vec![s]; used.insert(s); let mut b = s; while let Some(c) = ns(b).into_iter().find(|c| !used.contains(c)) { used.insert(c); px.push(c); b = c; } if px.len() > 6 { out.push(Raw { px, ends: [NONE as usize, NONE as usize] }); } }
    (out, nodes)
}

/// تنعيم بمنحني غاوسي يحافظ على الزوايا الحادة. القيمة الثالثة (السمك) تتنعم أكثر.
pub fn smooth(p: &[[f32; 3]], closed: bool, s: f32) -> Vec<[f32; 3]> {
    let n = p.len(); if n < 5 { return p.to_vec(); } let r = (s * 2.6).ceil() as i32; let span = 5i32.max(r);
    let at = |i: i32| -> [f32; 3] { if closed { p[i.rem_euclid(n as i32) as usize] } else { p[i.clamp(0, n as i32 - 1) as usize] } };
    // الزاوية: لفّة كبيرة خلال مسافة قصيرة، والأقوى بمكانها
    let turn: Vec<f32> = (0..n as i32).map(|i| { if !closed && (i < 3 || i > n as i32 - 4) { return 1.0; } let (a, b, c) = (at(i - span), at(i), at(i + span)); let (u, v) = ((b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1])); let l = u.0.hypot(u.1) * v.0.hypot(v.1); if l < 1e-3 { 1.0 } else { (u.0 * v.0 + u.1 * v.1) / l } }).collect();
    let corner = |i: i32| -> bool { let g = |i: i32| if closed { turn[i.rem_euclid(n as i32) as usize] } else { turn[i.clamp(0, n as i32 - 1) as usize] }; let t = g(i); t < 0.45 && (-span..=span).all(|k| g(i + k) > t || k >= 0 && g(i + k) >= t) };
    let cs: Vec<bool> = (0..n as i32).map(|i| corner(i) || !closed && (i == 0 || i == n as i32 - 1)).collect();
    let is = |i: i32| if closed { cs[i.rem_euclid(n as i32) as usize] } else { i < 0 || i >= n as i32 || cs[i as usize] };
    (0..n as i32).map(|i| {
        let me = at(i); let wide = { let rr = r * 2; let (mut t, mut k) = (0.0, 0.0); for q in -rr..=rr { let g = (-(q * q) as f32 / (2.0 * (s * 2.0) * (s * 2.0))).exp(); t += at(i + q)[2] * g; k += g; } t / k };
        if cs[i as usize] { return [me[0], me[1], wide]; }
        // ما نعبر الزاوية: النافذة متناظرة حتى الخط ما ينكمش
        let mut room = 0; while room < r && !is(i - room) && !is(i + room) { room += 1; }
        let (mut t, mut k) = ([0.0f32; 2], 0.0); for q in -room..=room { let g = (-(q * q) as f32 / (2.0 * s * s)).exp(); let p = at(i + q); t[0] += p[0] * g; t[1] += p[1] * g; k += g; }
        [t[0] / k, t[1] / k, wide] }).collect()
}

/// تبسيط: أقل نقاط بحيث ولا نقطة تبعد أكثر من `eps`، ولا السمك يفرق أكثر من `eps*1.5`.
pub fn simplify(p: &[[f32; 3]], eps: f32) -> Vec<usize> {
    let n = p.len(); if n < 3 { return (0..n).collect(); } let mut keep = vec![false; n]; keep[0] = true; keep[n - 1] = true; let mut st = vec![(0, n - 1)];
    while let Some((a, b)) = st.pop() { if b <= a + 1 { continue; } let (mut best, mut at) = (0.0f32, a);
        let long = (p[b][0] - p[a][0]).hypot(p[b][1] - p[a][1]);
        for i in a + 1..b { let (d, _) = crate::geom::seg_dist2(p[i][0], p[i][1], p[a][0], p[a][1], p[b][0], p[b][1]); let u = (i - a) as f32 / (b - a) as f32; let e = (d.sqrt() / eps).max((p[i][2] - p[a][2] - (p[b][2] - p[a][2]) * u).abs() / (eps * 2.0)); if e > best { best = e; at = i; } }
        if best > 1.0 || long < 1e-3 && b > a + 2 { let at = if at == a { (a + b) / 2 } else { at }; keep[at] = true; st.push((a, at)); st.push((at, b)); } }
    (0..n).filter(|i| keep[*i]).collect()
}

fn lines_of(on: &[bool], cov: &[f32], lb: &[u32], w: usize, h: usize, typical: f32, o: &Opt, color: &dyn Fn(usize) -> Option<[f32; 3]>) -> Vec<Line> {
    let dt = dist(on, w, h); let mut sk = on.to_vec(); thin(&mut sk, w, h);
    let (mut raw, nodes) = trace(&sk, w); drop(sk);
    // زوائد التنحيف: طرف حر أقصر من سمك الخط
    let count = |raw: &[Raw]| { let mut c = vec![0; nodes.len()]; for r in raw { for e in r.ends { if e != NONE as usize { c[e] += 1; } } } c };
    for _ in 0..2 { let c = count(&raw); raw.retain(|r| { let [a, b] = r.ends; if a == NONE as usize || b == NONE as usize { return true; } let (fa, fb) = (nodes[a].1 == 1 && c[a] == 1, nodes[b].1 == 1 && c[b] == 1); if fa == fb { return true; }
        let j = if fa { *r.px.last().unwrap() } else { r.px[0] }; (r.px.len() as f32) > dt[j] * 1.5 + 1.0 }); }
    // عند التقاطع: الخط المستمر يبقى خط واحد
    let whole = count(&raw);
    let mut segs: Vec<Option<(Vec<usize>, [usize; 2])>> = raw.into_iter().map(|r| Some((r.px, r.ends))).collect();
    let dir = |px: &[usize], end: bool| -> P { let n = px.len(); let k = ((typical * 2.5) as usize).clamp(3, 24).min(n - 1); let (a, b) = if end { (px[n - 1], px[n - 1 - k]) } else { (px[0], px[k]) }; let d = ((b % w) as f32 - (a % w) as f32, (b / w) as f32 - (a / w) as f32); let l = d.0.hypot(d.1).max(1e-3); (d.0 / l, d.1 / l) };
    for nd in 0..nodes.len() { loop {
        let ends: Vec<(usize, bool)> = segs.iter().enumerate().filter_map(|(i, s)| s.as_ref().map(|s| (i, s))).flat_map(|(i, s)| { let mut v = vec![]; if s.1[0] == nd { v.push((i, false)); } if s.1[1] == nd { v.push((i, true)); } v }).collect();
        if ends.len() < 2 { break; } let mut best = (if ends.len() == 2 { 2.0 } else { -0.55 }, 0, 0);
        for a in 0..ends.len() { for b in a + 1..ends.len() { let (p, q) = (dir(&segs[ends[a].0].as_ref().unwrap().0, ends[a].1), dir(&segs[ends[b].0].as_ref().unwrap().0, ends[b].1)); let d = p.0 * q.0 + p.1 * q.1; if d < best.0 { best = (d, a, b); } } }
        if best.2 == 0 { break; } let ((i, ie), (j, je)) = (ends[best.1], ends[best.2]);
        if i == j { let s = segs[i].as_mut().unwrap(); s.1 = [NONE as usize; 2]; continue; }
        let mut a = segs[i].take().unwrap(); let mut b = segs[j].take().unwrap(); if !ie { a.0.reverse(); a.1.swap(0, 1); } if je { b.0.reverse(); b.1.swap(0, 1); }
        // نتخطى بكسلات العقدة نفسها حتى ما يصير سنّ
        let cut = (typical * 0.35) as usize; let n = a.0.len(); if n > cut + 4 { a.0.truncate(n - cut); } let skip = if b.0.len() > cut + 4 { cut } else { 0 };
        a.0.extend_from_slice(&b.0[skip..]); segs[i] = Some((a.0, [a.1[0], b.1[1]])); } }
    let first = whole;
    let left: Vec<(Vec<usize>, [usize; 2])> = segs.into_iter().flatten().collect(); let c = first;
    let eps = 0.22 + 0.2 * o.smooth; let sig = 1.2 + 2.2 * o.smooth;
    left.into_iter().filter_map(|(px, ends)| {
        let closed = ends[0] == NONE as usize && ends[1] == NONE as usize; let n = px.len(); if n < 2 { return None; }
        let mut q: Vec<[f32; 3]> = { let mut v: Vec<[f32; 3]> = vec![]; for i in 0..n { let (a, b) = (px[i], px[(i + 1).min(n - 1)]); let (x0, y0, x1, y1) = ((a % w) as f32, (a / w) as f32, (b % w) as f32, (b / w) as f32); let l = (x1 - x0).hypot(y1 - y0); v.push([x0, y0, dt[a] * 2.0 - 1.0]); if l > 1.6 { let k = l.ceil() as usize; for t in 1..k { let u = t as f32 / k as f32; v.push([x0 + (x1 - x0) * u, y0 + (y1 - y0) * u, dt[a] * 2.0 - 1.0]); } } } v };
        let joined = |e: usize| e != NONE as usize && c[e] > 1;
        for (end, at) in [(ends[0], 0usize), (ends[1], usize::MAX)] { if joined(end) { let p = nodes[end].0; let wd = if at == 0 { q[0][2] } else { q[q.len() - 1][2] }; if at == 0 { q[0] = [p.0, p.1, wd]; } else { let k = q.len() - 1; q[k] = [p.0, p.1, wd]; } } }
        let pre = smooth(&q, closed, sig); let n = q.len();
        // مقطع عمودي على الخط: مجموع التغطية كل جهة = نص السمك الحقيقي
        let mut m: Vec<[f32; 3]> = (0..n).map(|i| { let k = 3usize; let (a, b) = if closed { (pre[(i + n - k.min(n - 1)) % n], pre[(i + k) % n]) } else { (pre[i.saturating_sub(k)], pre[(i + k).min(n - 1)]) }; let t = (b[0] - a[0], b[1] - a[1]); let l = t.0.hypot(t.1); if l < 1e-3 { return pre[i]; } let nn = (-t.1 / l, t.0 / l); let half = q[i][2].max(1.0) * 0.5 + 2.6;
            let side = |s: f32| { let mut sum = 0.0; let mut prev = 1.0f32; let mut d = 0.25; while d < half { let v = bil(cov, w, h, pre[i][0] + nn.0 * s * d, pre[i][1] + nn.1 * s * d); if v < 0.03 || v > prev + 0.12 && prev < 0.5 { break; } prev = prev.min(v); sum += v * 0.5; d += 0.5; } sum };
            let (a, b) = (side(1.0), side(-1.0)); let sh = ((a - b) * 0.5).clamp(-1.3, 1.3); [pre[i][0] + nn.0 * sh, pre[i][1] + nn.1 * sh, (a + b).max(0.35)] }).collect();
        // قرب التقاطع القياس يتلخبط: ناخذ السمك من بعيد شوية
        if !closed { let z = ((typical * 1.1) as usize + 2).min(n / 3); for (j, r) in [(joined(ends[0]), true), (joined(ends[1]), false)] { if j && z > 0 { let s = if r { m[z] } else { m[n - 1 - z] }; for k in 0..z { let i = if r { k } else { n - 1 - k }; m[i][2] = s[2]; m[i][0] = pre[i][0]; m[i][1] = pre[i][1]; } } } 
            // الطرف الحر: الهيكل يخلص قبل نهاية الخط بنص سمكه، ونهاية الخط دائرية فتغطيه
        }
        // قفزات السمك (خط ثاني لاصق): وسيط محلي
        let ws: Vec<f32> = m.iter().map(|p| p[2]).collect(); for i in 0..n { let a = i.saturating_sub(4); let mut v = ws[a..(i + 5).min(n)].to_vec(); v.sort_by(f32::total_cmp); m[i][2] = ws[i].min(v[v.len() / 2] * 1.25); }
        let mut s = smooth(&m, closed, sig * 0.8); if closed { let f = s[0]; s.push(f); }
        let mut keep = simplify(&s, eps);
        let sides = |i: usize| { let a = s[i.saturating_sub(3)]; let b = s[(i + 3).min(s.len() - 1)]; let t = (b[0] - a[0], b[1] - a[1]); let l = t.0.hypot(t.1).max(1e-3); let nn = (-t.1 / l, t.0 / l); let d = s[i][2] * 0.5 + 2.0; let g = |k: f32| { let (x, y) = ((s[i][0] + nn.0 * k).clamp(0.0, w as f32 - 1.0) as usize, (s[i][1] + nn.1 * k).clamp(0.0, h as f32 - 1.0) as usize); lb[y * w + x] }; (g(d), g(-d)) };
        // مكان تغيّر الجار نقطة ثابتة: هناك ينگص الخط بين جزئين
        let mut more = vec![]; for z in keep.windows(2) { let (mut a, mut b) = (z[0], z[1]); let (p, q) = (sides(a), sides(b)); if p == q || b - a < 4 { continue; } while b - a > 1 { let m = (a + b) / 2; if sides(m) == p { a = m; } else { b = m; } } more.push(a); more.push(b); } keep.extend(more); keep.sort(); keep.dedup();
        let mid = px[px.len() / 2];
        Some(Line { sides: keep.iter().map(|&i| sides(i)).collect(), pts: keep.iter().map(|&i| s[i]).collect(), closed, color: color(mid), free: (!closed && !joined(ends[0]), !closed && !joined(ends[1])) })
    }).collect()
}

pub fn extract(m: &Work, s: &Seg, o: &Opt) -> Result<Ink, String> {
    let (w, h) = (m.w, m.h); let mut on: Vec<bool> = s.ink.iter().map(|a| *a > 0.45).collect();
    // خط أرفع من بكسل تغطيته تتذبذب: الضعيف المتصل بقوي يكمله (عتبتين مثل Canny)، وحواف الخط العريض ما تدخل
    { let top = super::segment::slide(&s.ink, w, h, 2, true); let mut q: Vec<usize> = (0..w * h).filter(|&i| on[i]).collect(); while let Some(i) = q.pop() { let (x, y) = ((i % w) as i32, (i / w) as i32); for (dx, dy) in N8 { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if !on[j] && s.ink[j] > 0.17 && top[j] < 0.62 && s.ink[j] > top[j] * 0.5 { on[j] = true; q.push(j); } } } }
    let dt = dist(&on, w, h);
    JOB.at(3, 0.1)?;
    // السمك المألوف: وسيط سمك الهيكل
    let typical = { let mut sk = on.clone(); thin(&mut sk, w, h); let mut v: Vec<f32> = (0..w * h).filter(|&i| sk[i]).map(|i| dt[i] * 2.0 - 1.0).collect(); v.sort_by(f32::total_cmp); v.get(v.len() / 2).copied().unwrap_or(2.0).max(1.0) };
    JOB.at(3, 0.35)?;
    // المليان: كل مكان ندخل بيه دائرة أعرض من الخط بوضوح
    let r = typical * 0.95 + 1.0; let core: Vec<bool> = dt.iter().map(|d| *d > r).collect(); let off: Vec<bool> = core.iter().map(|c| !c).collect(); let back = dist(&off, w, h);
    let mut solid: Vec<bool> = (0..w * h).map(|i| on[i] && (core[i] || back[i] < r + 0.5)).collect(); drop(core); drop(off); drop(back);
    let (_, cs) = comps(&solid, w, h); let mut blobs = vec![];
    for v in cs { if (v.len() as f32) < typical * typical * 5.0 { for i in v { solid[i as usize] = false; } continue; } blobs.push(v); }
    let all = comps(&on, w, h).1; let mut line: Vec<bool> = (0..w * h).map(|i| on[i] && !solid[i]).collect(); let mut dots = vec![];
    // نقاط (نمش، لحية): قطعة لوحدها قصيرة ومدورة
    for v in &all { if v.iter().any(|i| solid[*i as usize]) { continue; } let bb = v.iter().fold([w, h, 0, 0], |b, i| { let (x, y) = (*i as usize % w, *i as usize / w); [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)] }); let (bw, bh) = ((bb[2] - bb[0]) as f32, (bb[3] - bb[1]) as f32);
        if bw.max(bh) > (typical * 2.6).max(5.0) || bw.max(bh) > bw.min(bh) * 2.4 + 1.0 { continue; }
        let (mut a, mut cx, mut cy) = (0.0, 0.0, 0.0); for y in bb[1].saturating_sub(2)..(bb[3] + 2).min(h) { for x in bb[0].saturating_sub(2)..(bb[2] + 2).min(w) { let c = s.ink[y * w + x]; a += c; cx += c * x as f32; cy += c * y as f32; } }
        for i in v { line[*i as usize] = false; } if a > 1.0 { dots.push(Dot { c: (cx / a, cy / a), r: (a / std::f32::consts::PI).sqrt(), on: s.lab[v[0] as usize] }); } }
    JOB.at(3, 0.5)?;
    let mut lines = lines_of(&line, &s.ink, &s.lab, w, h, typical, o, &|_| None);
    JOB.at(3, 0.8)?;
    // خطوط ملونة رفيعة: نفس الطريقة بلونها
    if !s.tints.is_empty() {
        let reach = (3.0 * m.k.max(1.0)) as u32; let mut id = s.tint.clone(); let mut front: Vec<usize> = (0..w * h).filter(|&i| id[i] != NONE).collect(); for _ in 0..reach { let mut nx = vec![]; for &i in &front { let (x, y) = ((i % w) as i32, (i / w) as i32); for (dx, dy) in &N8[..4] { let (a, b) = (x + dx, y + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let j = b as usize * w + a as usize; if id[j] == NONE && s.ink[j] < 0.5 { id[j] = id[i]; nx.push(j); } } } front = nx; }
        let cov: Vec<f32> = (0..w * h).map(|i| { if id[i] == NONE { return 0.0; } let (f, t) = (s.regions[s.lab[i] as usize].color, s.tints[id[i] as usize]); let d = [f[0] - t[0], f[1] - t[1], f[2] - t[2]]; let q = d[0] * d[0] + d[1] * d[1] + d[2] * d[2]; if q < 9.0 { return 0.0; } let p = m.lab[i]; (((f[0] - p[0]) * d[0] + (f[1] - p[1]) * d[1] + (f[2] - p[2]) * d[2]) / q).clamp(0.0, 1.0) }).collect();
        let on: Vec<bool> = cov.iter().map(|c| *c > 0.45).collect(); let t = 2.0 * m.k.max(1.0);
        // لون الخط: وسط الي بيه تغطية عالية حواليه
        let v = lines_of(&on, &cov, &s.lab, w, h, t, o, &|i| { if id[i] == NONE { None } else { Some(s.tints[id[i] as usize]) } });
        for mut l in v { if l.color.is_none() || l.len() < t * 3.0 { continue; }
            // الطرف القريب من خط الحبر انگص حتى ما يتلخبط اللون: نمده لحد الحبر
            for end in [false, true] { let n = l.pts.len(); if n < 2 { break; } let (a, b) = if end { (l.pts[n - 1], l.pts[n - 2]) } else { (l.pts[0], l.pts[1]) }; let d = (a[0] - b[0], a[1] - b[1]); let q = d.0.hypot(d.1).max(1e-3); let mut hit = 0.0; let mut u = 1.0; while u < t * 3.5 { let (x, y) = (a[0] + d.0 / q * u, a[1] + d.1 / q * u); if x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 { break; } if s.ink[y as usize * w + x as usize] > 0.5 { hit = u; break; } u += 0.5; }
                if hit > 0.0 { let p = [a[0] + d.0 / q * hit, a[1] + d.1 / q * hit, a[2]]; let sd = if end { *l.sides.last().unwrap() } else { l.sides[0] }; if end { l.pts.push(p); l.sides.push(sd); } else { l.pts.insert(0, p); l.sides.insert(0, sd); } } }
            lines.push(l); }
    }
    lines.retain(|l| l.len() > typical * 0.8 || l.color.is_none() && !l.free.0 && !l.free.1);
    JOB.at(3, 1.0)?;
    let blobs = blobs.into_iter().map(|v| { let (poly, bb) = super::shape::blob(&v, &s.ink, w, h, o); let n = v.len() as f32; let c = v.iter().fold((0.0, 0.0), |c, i| (c.0 + (*i as usize % w) as f32, c.1 + (*i as usize / w) as f32));
        let mut votes = std::collections::BTreeMap::new(); for i in &v { *votes.entry(s.lab[*i as usize]).or_insert(0) += 1; }
        // المحيط يحسم مو الجوه: كل بكسل جوه انوزع أصلاً على أقرب جار
        Blob { poly, area: n, c: (c.0 / n, c.1 / n), bb, on: votes.into_iter().max_by_key(|x| x.1).map_or(NONE, |x| x.0), mask: v } }).filter(|b| b.poly.len() > 2).collect();
    Ok(Ink { lines, blobs, dots, width: typical })
}
