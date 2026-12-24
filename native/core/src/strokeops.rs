//! أدوات تعديل الخطوط بعد رسمها (فكرة من OpenToonz وGrease Pencil، الكود مكتوب من الصفر):
//! الكيّ (تنعيم)، المغناطيس (سحب ناعم)، التثخين/الترقيق، القص، والتعبئة الذكية ويا سد الفجوات.

use crate::geom::Fcmp;
use crate::model::Pt;

/// وزن ناعم حسب البعد عن مركز الفرشاة (1 بالمركز، 0 بالحافة).
fn falloff(d: f32, r: f32) -> f32 {
    if d >= r { 0.0 } else { let t = 1.0 - d / r; t * t * (3.0 - 2.0 * t) }
}

/// الكيّ: يقرّب كل نقطة داخل الدائرة من متوسط جيرانها. يرجّع None إذا ما تغيّر شي.
pub fn smooth(pts: &[Pt], closed: bool, cx: f32, cy: f32, r: f32, strength: f32) -> Option<Vec<Pt>> {
    let n = pts.len();
    if n < 3 { return None; }
    let mut out = pts.to_vec();
    let mut changed = false;
    for i in 0..n {
        let (prev, next) = if closed { ((i + n - 1) % n, (i + 1) % n) } else if i == 0 || i == n - 1 { continue } else { (i - 1, i + 1) };
        let w = falloff(((pts[i].x - cx).powi(2) + (pts[i].y - cy).powi(2)).sqrt(), r) * strength.clamp(0.0, 1.0);
        if w <= 0.0 { continue; }
        let mx = (pts[prev].x + pts[next].x) * 0.5;
        let my = (pts[prev].y + pts[next].y) * 0.5;
        out[i].x += (mx - pts[i].x) * w;
        out[i].y += (my - pts[i].y) * w;
        out[i].p += ((pts[prev].p + pts[next].p) * 0.5 - pts[i].p) * w;
        changed = true;
    }
    changed.then_some(out)
}

/// المغناطيس: يسحب النقاط القريبة باتجاه حركة الإصبع، القريبة أكثر من البعيدة.
pub fn magnet(pts: &[Pt], cx: f32, cy: f32, r: f32, dx: f32, dy: f32) -> Option<Vec<Pt>> {
    let mut changed = false;
    let out = pts.iter().map(|p| {
        let w = falloff(((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt(), r);
        if w > 0.0 { changed = true; Pt { x: p.x + dx * w, y: p.y + dy * w, p: p.p } } else { *p }
    }).collect();
    changed.then_some(out)
}

/// التثخين (k>0) أو الترقيق (k<0): يغيّر ضغط النقاط فيتغيّر عرض الخط بذاك المكان.
pub fn thickness(pts: &[Pt], cx: f32, cy: f32, r: f32, k: f32) -> Option<Vec<Pt>> {
    let mut changed = false;
    let out = pts.iter().map(|p| {
        let w = falloff(((p.x - cx).powi(2) + (p.y - cy).powi(2)).sqrt(), r);
        if w > 0.0 { changed = true; Pt { p: (p.p * (1.0 + k * w)).clamp(0.05, 1.0), ..*p } } else { *p }
    }).collect();
    changed.then_some(out)
}

/// القص: يلكه أقرب مقطع للنقطة ويقسم الخط هناك. للخط المسكّر يفتحه من نقطة القص.
/// يرجّع (أجزاء الخط، موضع القص). القطعة الأقصر من نقطتين تنهمل.
pub fn cut(pts: &[Pt], closed: bool, x: f32, y: f32, tol: f32) -> Option<Vec<Vec<Pt>>> {
    let n = pts.len();
    if n < 2 { return None; }
    let segs = if closed { n } else { n - 1 };
    let mut best = (f32::MAX, 0usize, 0.0f32);
    for i in 0..segs {
        let a = pts[i]; let b = pts[(i + 1) % n];
        let (vx, vy) = (b.x - a.x, b.y - a.y);
        let l2 = vx * vx + vy * vy;
        let t = if l2 > 0.0 { (((x - a.x) * vx + (y - a.y) * vy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = ((a.x + vx * t - x).powi(2) + (a.y + vy * t - y).powi(2)).sqrt();
        if d < best.0 { best = (d, i, t); }
    }
    if best.0 > tol { return None; }
    let (_, i, t) = best;
    let a = pts[i]; let b = pts[(i + 1) % n];
    let m = Pt { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, p: a.p + (b.p - a.p) * t };
    if closed {
        let mut ring = vec![m];
        for k in 1..=n { ring.push(pts[(i + k) % n]); }
        ring.push(m);
        return Some(vec![ring]);
    }
    let mut first: Vec<Pt> = pts[..=i].to_vec(); first.push(m);
    let mut second = vec![m]; second.extend_from_slice(&pts[i + 1..]);
    let parts: Vec<Vec<Pt>> = [first, second].into_iter().filter(|p| p.len() >= 2 && path_len(p) > 0.5).collect();
    if parts.is_empty() { None } else { Some(parts) }
}

fn path_len(p: &[Pt]) -> f32 { p.windows(2).map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()).sum() }

/// قناع ثنائي بسيط.
struct Mask { w: usize, h: usize, d: Vec<bool> }

impl Mask {
    fn new(w: usize, h: usize) -> Mask { Mask { w, h, d: vec![false; w * h] } }
    fn get(&self, x: i64, y: i64) -> bool { x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h && self.d[y as usize * self.w + x as usize] }
    /// تعبئة مضلّع بقاعدة زوجي/فردي.
    fn fill_poly(&mut self, poly: &[(f32, f32)]) {
        if poly.len() < 3 { return; }
        let ymin = poly.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
        let ymax = (poly.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(self.h.saturating_sub(1));
        let mut xs = Vec::new();
        for y in ymin..=ymax {
            let yc = y as f32 + 0.5;
            xs.clear();
            for k in 0..poly.len() {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                if (a.1 <= yc) != (b.1 <= yc) { xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0)); }
            }
            xs.sort_by(|a, b| a.fcmp(b));
            for c in xs.chunks(2) {
                if c.len() < 2 { break; }
                let x0 = (c[0] - 0.5).ceil().max(0.0) as usize;
                let x1 = ((c[1] - 0.5).floor().max(-1.0)) as i64;
                for x in x0 as i64..=x1.min(self.w as i64 - 1) { self.d[y * self.w + x as usize] = true; }
            }
        }
    }
    /// خط سميك (نصف قطر r) بين نقطتين.
    fn line(&mut self, a: (f32, f32), b: (f32, f32), r: f32) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let steps = (len / 0.5).ceil().max(1.0) as usize;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            self.disc(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r);
        }
    }
    fn disc(&mut self, cx: f32, cy: f32, r: f32) {
        let r = r.max(0.5);
        let (x0, x1) = ((cx - r).floor().max(0.0) as usize, ((cx + r).ceil().max(0.0) as usize).min(self.w.saturating_sub(1)));
        let (y0, y1) = ((cy - r).floor().max(0.0) as usize, ((cy + r).ceil().max(0.0) as usize).min(self.h.saturating_sub(1)));
        for y in y0..=y1 { for x in x0..=x1 {
            if (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2) <= r * r { self.d[y * self.w + x] = true; }
        } }
    }
    /// توسيع بمسافة إقليدية تقريبية (تحويل مسافة بممرّين).
    fn dilate(&self, r: f32) -> Mask {
        if r <= 0.0 { return Mask { w: self.w, h: self.h, d: self.d.clone() }; }
        let (w, h) = (self.w, self.h);
        let inf = 1e9f32;
        let mut dist: Vec<f32> = self.d.iter().map(|&v| if v { 0.0 } else { inf }).collect();
        let (a, b) = (1.0f32, std::f32::consts::SQRT_2);
        for y in 0..h { for x in 0..w {
            let i = y * w + x; let mut v = dist[i];
            if x > 0 { v = v.min(dist[i - 1] + a); }
            if y > 0 { v = v.min(dist[i - w] + a); if x > 0 { v = v.min(dist[i - w - 1] + b); } if x + 1 < w { v = v.min(dist[i - w + 1] + b); } }
            dist[i] = v;
        } }
        for y in (0..h).rev() { for x in (0..w).rev() {
            let i = y * w + x; let mut v = dist[i];
            if x + 1 < w { v = v.min(dist[i + 1] + a); }
            if y + 1 < h { v = v.min(dist[i + w] + a); if x + 1 < w { v = v.min(dist[i + w + 1] + b); } if x > 0 { v = v.min(dist[i + w - 1] + b); } }
            dist[i] = v;
        } }
        Mask { w, h, d: dist.iter().map(|&v| v <= r).collect() }
    }
}

/// التعبئة الذكية: `walls` = مضلعات الخطوط (حدودها الخارجية) بإحداثيات اللوحة، و`seed` نقطة اللمس.
/// `gap` = أكبر فتحة تنسد تلقائياً. يرجّع حدود المنطقة كمضلّع بإحداثيات اللوحة.
pub fn smart_fill(walls: &[Vec<(f32, f32)>], lines: &[(Vec<(f32, f32)>, f32)], width: f32, height: f32, seed: (f32, f32), gap: f32) -> Result<Vec<(f32, f32)>, String> {
    let s = (1024.0 / width.max(height)).min(2.0);
    let (w, h) = ((width * s).ceil() as usize + 2, (height * s).ceil() as usize + 2);
    let mut m = Mask::new(w, h);
    for p in walls {
        let q: Vec<(f32, f32)> = p.iter().map(|&(x, y)| (x * s + 1.0, y * s + 1.0)).collect();
        m.fill_poly(&q);
    }
    for (l, r) in lines {
        for k in 1..l.len() { m.line((l[k - 1].0 * s + 1.0, l[k - 1].1 * s + 1.0), (l[k].0 * s + 1.0, l[k].1 * s + 1.0), (r * s).max(0.6)); }
    }
    // سد الفجوات: كل طرف خط مفتوح ينربط بأقرب نقطة على خط ثاني (أو بعيدة على نفس الخط) إذا البعد أقل من gap
    for (li, (l, r)) in lines.iter().enumerate() {
        if l.len() < 2 || gap <= 0.0 { continue; }
        let closed = l.len() > 2 && (l[0].0 - l[l.len() - 1].0).abs() + (l[0].1 - l[l.len() - 1].1).abs() < 0.01;
        if closed { continue; }
        for &(ei, e) in &[(0usize, l[0]), (l.len() - 1, l[l.len() - 1])] {
            let mut best: Option<((f32, f32), f32)> = None;
            for (lj, (m2, r2)) in lines.iter().enumerate() {
                // البعد على طول نفس الخط: نتجاهل النقاط القريبة من الطرف حتى ما ينربط بنفسه
                let mut along = 0.0f32;
                let order: Vec<usize> = if lj == li && ei != 0 { (0..m2.len()).rev().collect() } else { (0..m2.len()).collect() };
                let mut prev: Option<(f32, f32)> = None;
                for k in order {
                    let q = m2[k];
                    if let Some(pq) = prev { along += ((q.0 - pq.0).powi(2) + (q.1 - pq.1).powi(2)).sqrt(); }
                    prev = Some(q);
                    if lj == li && along < gap * 2.0 + r * 4.0 { continue; }
                    let d = ((q.0 - e.0).powi(2) + (q.1 - e.1).powi(2)).sqrt() - r - r2;
                    if d <= gap && best.map_or(true, |b| d < b.1) { best = Some((q, d)); }
                }
            }
            if let Some((q, _)) = best { m.line((e.0 * s + 1.0, e.1 * s + 1.0), (q.0 * s + 1.0, q.1 * s + 1.0), (r * s).max(0.8)); }
        }
    }
    let wall = m;
    let (sx, sy) = ((seed.0 * s + 1.0) as i64, (seed.1 * s + 1.0) as i64);
    if !(sx > 0 && sy > 0 && (sx as usize) < w - 1 && (sy as usize) < h - 1) { return Err("المس داخل اللوحة".into()); }
    if wall.get(sx, sy) { return Err("لمست فوق خط؛ المس داخل المنطقة الفارغة".into()); }
    // تعبئة بالفيضان
    let mut region = Mask::new(w, h);
    let mut stack = vec![(sx, sy)];
    region.d[sy as usize * w + sx as usize] = true;
    while let Some((x, y)) = stack.pop() {
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if nx <= 0 || ny <= 0 || nx as usize >= w - 1 || ny as usize >= h - 1 {
                return Err("المنطقة مو مسكّرة: كبّر «سد الفجوات» أو سكّر الخط".into());
            }
            let i = ny as usize * w + nx as usize;
            if !region.d[i] && !wall.d[i] { region.d[i] = true; stack.push((nx, ny)); }
        }
    }
    // تمتد التعبئة لنص الخط تحته حتى ما يبقى فراغ أبيض بين اللون والخط
    let maxr = lines.iter().map(|l| l.1).fold(1.0f32, f32::max) * s;
    let grown = region.dilate(maxr);
    let mut fin = Mask::new(w, h);
    for i in 0..w * h { fin.d[i] = grown.d[i] && (region.d[i] || wall.d[i]); }
    let c = trace(&fin).ok_or("ما لكيت حدود المنطقة")?;
    let pts: Vec<Pt> = c.iter().map(|&(x, y)| Pt { x: (x - 1.0) / s, y: (y - 1.0) / s, p: 1.0 }).collect();
    let simp = crate::stroke::simplify(&pts, 0.6 / s);
    if simp.len() < 3 { return Err("المنطقة صغيرة كلش".into()); }
    Ok(simp.iter().map(|p| (p.x, p.y)).collect())
}

/// تتبّع الحدود الخارجية للمنطقة (Moore) ويرجّع نقاط الزوايا.
fn trace(m: &Mask) -> Option<Vec<(f32, f32)>> {
    let start = (0..m.w * m.h).find(|&i| m.d[i])?;
    let (sx, sy) = ((start % m.w) as i64, (start / m.w) as i64);
    const DIRS: [(i64, i64); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
    let mut out = vec![(sx as f32 + 0.5, sy as f32 + 0.5)];
    let (mut cx, mut cy) = (sx, sy);
    let mut dir = 6usize; // جينا من فوق
    for _ in 0..(m.w * m.h * 4) {
        let mut found = false;
        for k in 0..8 {
            let d = (dir + 6 + k) % 8;
            let (nx, ny) = (cx + DIRS[d].0, cy + DIRS[d].1);
            if m.get(nx, ny) { cx = nx; cy = ny; dir = d; found = true; break; }
        }
        if !found || (cx == sx && cy == sy) { break; }
        out.push((cx as f32 + 0.5, cy as f32 + 0.5));
    }
    Some(out)
}

/// يعيد أخذ عينات الخط بعدد نقاط ثابت على مسافات متساوية (للمطابقة بين رسمتين).
pub fn resample(pts: &[Pt], n: usize) -> Vec<Pt> {
    if pts.is_empty() || n == 0 { return vec![]; }
    if pts.len() == 1 { return vec![pts[0]; n]; }
    let mut cum = vec![0.0f32];
    for w in pts.windows(2) { cum.push(cum.last().unwrap() + ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()); }
    let total = *cum.last().unwrap();
    let mut out = Vec::with_capacity(n);
    let mut j = 0;
    for i in 0..n {
        let d = if n == 1 { 0.0 } else { total * i as f32 / (n - 1) as f32 };
        while j + 1 < cum.len() - 1 && cum[j + 1] < d { j += 1; }
        let seg = (cum[j + 1] - cum[j]).max(1e-6);
        let t = ((d - cum[j]) / seg).clamp(0.0, 1.0);
        let (a, b) = (pts[j], pts[j + 1]);
        out.push(Pt { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, p: a.p + (b.p - a.p) * t });
    }
    out
}

/// إذا الخط الثاني مرسوم بالاتجاه المعاكس نقلبه حتى تتطابق البدايات.
pub fn align_direction(a: &[Pt], b: &[Pt]) -> Vec<Pt> {
    if a.is_empty() || b.is_empty() { return b.to_vec(); }
    let d = |p: &Pt, q: &Pt| (p.x - q.x).powi(2) + (p.y - q.y).powi(2);
    let same = d(&a[0], &b[0]) + d(&a[a.len() - 1], &b[b.len() - 1]);
    let rev = d(&a[0], &b[b.len() - 1]) + d(&a[a.len() - 1], &b[0]);
    if rev < same { b.iter().rev().copied().collect() } else { b.to_vec() }
}

/// تحويل شكل مغلق لشكل مغلق (مثل مربع → دائرة): نقسّم الشكلين بنفس عدد النقاط حول المحيط،
/// ونختار نقطة البداية والاتجاه الي يخلّي النقاط أقرب ما يكون، حتى الشكل ما يلتوي بالنص.
pub fn match_closed(a: &[Pt], b: &[Pt], n: usize) -> (Vec<Pt>, Vec<Pt>) {
    let close = |v: &[Pt]| { let mut v = v.to_vec(); if let Some(f) = v.first().copied() { v.push(f); } v };
    let mut pa = resample(&close(a), n + 1); pa.pop();
    let mut pb = resample(&close(b), n + 1); pb.pop();
    if pa.len() != n || pb.len() != n || n < 3 { return (pa, pb); }
    // نطابق المركزين حتى نقارن الشكل مو المكان
    let c = |v: &[Pt]| { let (sx, sy) = v.iter().fold((0.0, 0.0), |s, p| (s.0 + p.x, s.1 + p.y)); (sx / v.len() as f32, sy / v.len() as f32) };
    let (ca, cb) = (c(&pa), c(&pb));
    let (mut best, mut bshift, mut brev) = (f32::MAX, 0usize, false);
    for rev in [false, true] {
        for sh in 0..n {
            let mut d = 0.0;
            for i in 0..n {
                let j = if rev { (sh + n - i) % n } else { (sh + i) % n };
                let (p, q) = (pa[i], pb[j]);
                d += ((p.x - ca.0) - (q.x - cb.0)).powi(2) + ((p.y - ca.1) - (q.y - cb.1)).powi(2);
                if d >= best { break; }
            }
            if d < best { best = d; bshift = sh; brev = rev; }
        }
    }
    let out = (0..n).map(|i| pb[if brev { (bshift + n - i) % n } else { (bshift + i) % n }]).collect();
    (pa, out)
}

fn lerp_u32_color(a: u32, b: u32, t: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
    let mut out = 0u32;
    for s in [0, 8, 16, 24] { out |= ((ch(a, s) + (ch(b, s) - ch(a, s)) * t).round().clamp(0.0, 255.0) as u32) << s; }
    out
}

/// الرسمة الوسيطة بين خليتين عند نسبة t (0..1). الخطوط تتطابق بالترتيب؛ الزايدة تختفي تدريجياً.
pub fn inbetween(a: &[crate::model::Stroke], b: &[crate::model::Stroke], t: f32, ease: impl Fn(f32) -> f32) -> Vec<crate::model::Stroke> {
    use crate::model::Stroke;
    let k = ease(t.clamp(0.0, 1.0));
    let mut out = vec![];
    for i in 0..a.len().max(b.len()) {
        match (a.get(i), b.get(i)) {
            (Some(sa), Some(sb)) => {
                let n = sa.points.len().max(sb.points.len()).clamp(2, 400);
                let closed_pair = (sa.closed || sa.fill.is_some()) && (sb.closed || sb.fill.is_some()) && sa.points.len() > 2 && sb.points.len() > 2;
                let (pa, pb) = if closed_pair { match_closed(&sa.points, &sb.points, n.max(48)) }
                    else { (resample(&sa.points, n), resample(&align_direction(&sa.points, &sb.points), n)) };
                let points = pa.iter().zip(&pb).map(|(p, q)| Pt { x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k, p: p.p + (q.p - p.p) * k }).collect();
                out.push(Stroke { id: 0, points, width: sa.width + (sb.width - sa.width) * k, color: lerp_u32_color(sa.color, sb.color, k),
                    fill: match (sa.fill, sb.fill) { (Some(x), Some(y)) => Some(lerp_u32_color(x, y, k)), (x, y) => if k < 0.5 { x } else { y } },
                    opacity: sa.opacity + (sb.opacity - sa.opacity) * k, closed: if k < 0.5 { sa.closed } else { sb.closed }, skin: None, ..sa.clone() });
            }
            (Some(s), None) => out.push(Stroke { id: 0, opacity: s.opacity * (1.0 - k), skin: None, ..s.clone() }),
            (None, Some(s)) => out.push(Stroke { id: 0, opacity: s.opacity * k, skin: None, ..s.clone() }),
            _ => {}
        }
    }
    out.retain(|s| s.opacity > 0.01);
    out
}

/// الخط الذكي (مثل Nemo/QuickShape): يتعرّف على خط مستقيم أو دائرة/بيضوي أو مثلث أو مربع/مستطيل مرسوم باليد
/// ويرجّع نسخة نظيفة منه. يرجع None إذا الرسمة مو قريبة من أي شكل (فتبقى مثل ما هي).
pub fn recognize_shape(pts: &[Pt]) -> Option<(&'static str, Vec<Pt>, bool)> {
    if pts.len() < 4 { return None; }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in pts { x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y); }
    let diag = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
    if diag < 8.0 { return None; }
    let pr = pts.iter().map(|p| p.p).sum::<f32>() / pts.len() as f32;
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let len: f32 = pts.windows(2).map(|w| ((w[1].x - w[0].x).powi(2) + (w[1].y - w[0].y).powi(2)).sqrt()).sum();
    // 1) خط مستقيم: كل النقاط قريبة من الوتر، والطول قريب من المسافة بين الطرفين
    let chord = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    if chord > 0.0 {
        let maxd = pts.iter().map(|p| ((b.x - a.x) * (a.y - p.y) - (a.x - p.x) * (b.y - a.y)).abs() / chord).fold(0.0, f32::max);
        if maxd < chord * 0.05 && len < chord * 1.12 {
            return Some(("line", vec![Pt { x: a.x, y: a.y, p: pr }, Pt { x: b.x, y: b.y, p: pr }], false));
        }
    }
    // الشكل لازم يكون مقفول تقريباً (البداية قريبة من النهاية)
    if chord > diag * 0.25 || len < diag * 1.5 { return None; }
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (rx, ry) = (((x1 - x0) / 2.0).max(1.0), ((y1 - y0) / 2.0).max(1.0));
    // 2) بيضوي: البعد الطبيعي عن المحيط لكل نقطة
    let ell_err = pts.iter().map(|p| { let d = (((p.x - cx) / rx).powi(2) + ((p.y - cy) / ry).powi(2)).sqrt(); (d - 1.0).abs() }).sum::<f32>() / pts.len() as f32;
    // 3) مضلّع: نبسّط الخط ونعد الزوايا
    let mut closed = pts.to_vec(); closed.push(pts[0]);
    let simp = crate::stroke::simplify(&closed, diag * 0.07);
    let mut corners: Vec<Pt> = simp.clone();
    if corners.len() > 1 && { let (f, l) = (corners[0], corners[corners.len() - 1]); ((f.x - l.x).powi(2) + (f.y - l.y).powi(2)).sqrt() < diag * 0.1 } { corners.pop(); }
    let poly_err = |poly: &[Pt]| -> f32 {
        let n = poly.len();
        pts.iter().map(|p| (0..n).map(|i| { let (q, r) = (poly[i], poly[(i + 1) % n]); crate::geom::seg_dist2(p.x, p.y, q.x, q.y, r.x, r.y).0.sqrt() }).fold(f32::MAX, f32::min)).sum::<f32>() / pts.len() as f32 / diag
    };
    let poly_kind = match corners.len() { 3 => Some("triangle"), 4 => Some("rectangle"), _ => None };
    let pe = poly_kind.map(|_| poly_err(&corners)).unwrap_or(f32::MAX);
    if pe < 0.03 && pe * 6.0 < ell_err {
        let mut out = corners.clone();
        if poly_kind == Some("rectangle") {
            // إذا الأضلاع تقريباً أفقية وعمودية نخليه مستطيل مضبوط
            let axis = (0..4).all(|i| { let (q, r) = (corners[i], corners[(i + 1) % 4]); let ang = (r.y - q.y).atan2(r.x - q.x).abs() % std::f32::consts::FRAC_PI_2; ang < 0.2 || ang > std::f32::consts::FRAC_PI_2 - 0.2 });
            if axis { out = vec![Pt { x: x0, y: y0, p: pr }, Pt { x: x1, y: y0, p: pr }, Pt { x: x1, y: y1, p: pr }, Pt { x: x0, y: y1, p: pr }]; }
        }
        for p in out.iter_mut() { p.p = pr; }
        return Some((poly_kind.unwrap(), out, true));
    }
    if ell_err < 0.12 {
        // دائرة إذا القطرين متقاربين
        let (rx, ry) = if (rx - ry).abs() < 0.12 * rx.max(ry) { let r = (rx + ry) / 2.0; (r, r) } else { (rx, ry) };
        let n = 64;
        let pts = (0..n).map(|i| { let t = i as f32 / n as f32 * std::f32::consts::TAU; Pt { x: cx + rx * t.cos(), y: cy + ry * t.sin(), p: pr } }).collect();
        return Some((if rx == ry { "circle" } else { "ellipse" }, pts, true));
    }
    None
}

/// تقاطع قطعتين: يرجع t على القطعة الأولى (0..1) إذا يتقاطعون.
fn seg_hit(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)) -> Option<f32> {
    let (r, s) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-9 { return None; }
    let t = ((c.0 - a.0) * s.1 - (c.1 - a.1) * s.0) / den;
    let u = ((c.0 - a.0) * r.1 - (c.1 - a.1) * r.0) / den;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) { Some(t) } else { None }
}

/// قص الخط الزايد (Vector Trim مثل Nemo): الجزء الملموس من الخط بين أقرب تقاطعين ويا الخطوط الثانية ينمسح.
/// يرجع القطع الباقية (ممكن تكون صفر إذا الخط ما يتقاطع ويا شي، فينمسح كله).
pub fn trim(pts: &[Pt], others: &[Vec<(f32, f32)>], x: f32, y: f32) -> Option<Vec<Vec<Pt>>> {
    if pts.len() < 2 { return None; }
    // موقع اللمسة على الخط كرقم مستمر (رقم القطعة + نسبة)
    let mut best = (f32::MAX, 0.0f32);
    for i in 0..pts.len() - 1 {
        let (d, t) = crate::geom::seg_dist2(x, y, pts[i].x, pts[i].y, pts[i + 1].x, pts[i + 1].y);
        if d < best.0 { best = (d, i as f32 + t); }
    }
    let tap = best.1;
    let mut hits: Vec<f32> = vec![];
    for i in 0..pts.len() - 1 {
        let (a, b) = ((pts[i].x, pts[i].y), (pts[i + 1].x, pts[i + 1].y));
        for o in others { for w in o.windows(2) { if let Some(t) = seg_hit(a, b, w[0], w[1]) { hits.push(i as f32 + t); } } }
    }
    let lo = hits.iter().cloned().filter(|&h| h < tap - 1e-4).fold(f32::MIN, f32::max);
    let hi = hits.iter().cloned().filter(|&h| h > tap + 1e-4).fold(f32::MAX, f32::min);
    let at = |t: f32| { let i = (t.floor() as usize).min(pts.len() - 2); let k = t - i as f32; let (p, q) = (pts[i], pts[i + 1]);
        Pt { x: p.x + (q.x - p.x) * k, y: p.y + (q.y - p.y) * k, p: p.p + (q.p - p.p) * k } };
    let mut out = vec![];
    if lo > f32::MIN {
        let mut a: Vec<Pt> = pts[..=lo.floor() as usize].to_vec(); a.push(at(lo));
        if a.len() >= 2 { out.push(a); }
    }
    if hi < f32::MAX {
        let mut b = vec![at(hi)]; b.extend_from_slice(&pts[(hi.floor() as usize + 1).min(pts.len())..]);
        if b.len() >= 2 { out.push(b); }
    }
    Some(out)
}
