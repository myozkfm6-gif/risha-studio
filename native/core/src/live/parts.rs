//! فهم الأجزاء من الهندسة وحدها: العيون أول (أبيض جواه بؤبؤ)، الوجه الي يحيطها، بعده الشعر والرقبة والجذع، والأطراف سلسلة قطع متلامسة.
//! الي ما تتضح حدوده ينكتب بدرجة ثقة قليلة أو ينترك للمستخدم؛ ما نخترع مفاصل.
use super::*;
use super::ink::{Blob, Dot, Ink, Line};
use super::segment::{measure, Region, Seg, NONE};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct Part { /// معرف ثابت (head، arm_upper_l…)
    pub key: String, pub name: String, pub group: String, pub regions: Vec<u32>, pub lines: Vec<Line>, pub blobs: Vec<Blob>, pub dots: Vec<Dot>, pub fills: Vec<(Vec<P>, [f32; 3])>, /// تصحيحات فوگ الكل
    pub patches: Vec<(Vec<P>, [f32; 3])>, /// (منطقة، مركز، نصف قطر): امتداد مخفي جوه الجزء الي فوگه عند المفصل
    pub extra: Vec<(u32, P, f32)>, pub pivot: Option<P> }
#[derive(Clone, Debug)]
pub struct Joint { pub name: &'static str, pub at: P, pub sure: f32 }
#[derive(Default)]
pub struct Figure { pub parts: Vec<Part>, pub joints: Vec<Joint>, pub bg: Option<[f32; 3]>, pub face: bool, pub lab: Vec<u32>, pub regions: Vec<Region> }

#[derive(Clone, Copy, Debug)]
struct Touch { n: f32, x: f32, y: f32, bb: [f32; 4] }
type Touches = BTreeMap<(u32, u32), Touch>;
fn touches(lb: &[u32], w: usize, h: usize) -> Touches {
    let mut t: Touches = BTreeMap::new(); for i in 0..w * h { let (x, y) = (i % w, i / w); for (ok, j) in [(x + 1 < w, i + 1), (y + 1 < h, i + w)] { if ok && lb[i] != lb[j] { let e = t.entry((lb[i].min(lb[j]), lb[i].max(lb[j]))).or_insert(Touch { n: 0.0, x: 0.0, y: 0.0, bb: [f32::MAX, f32::MAX, 0.0, 0.0] }); let (x, y) = (x as f32, y as f32); e.n += 1.0; e.x += x; e.y += y; e.bb = [e.bb[0].min(x), e.bb[1].min(y), e.bb[2].max(x), e.bb[3].max(y)]; } } }
    for e in t.values_mut() { e.x /= e.n; e.y /= e.n; } t
}
fn touch(t: &Touches, a: u32, b: u32) -> Option<Touch> { t.get(&(a.min(b), a.max(b))).copied() }
fn near(t: &Touches, a: u32) -> Vec<(u32, Touch)> { t.iter().filter_map(|((x, y), v)| if *x == a { Some((*y, *v)) } else if *y == a { Some((*x, *v)) } else { None }).collect() }

/// يقص منطقة بحاجز: كل قطعة كبيرة تصير منطقة جديدة، والفتات يرجع لجاره.
fn slice(lab: &mut [u32], regions: &mut Vec<Region>, r: u32, wall: &HashSet<u32>, w: usize, min: usize) -> bool {
    let px: Vec<u32> = (0..lab.len() as u32).filter(|i| lab[*i as usize] == r).collect(); let mut id: std::collections::HashMap<u32, u32> = Default::default(); let mut size = vec![];
    for s in &px { if id.contains_key(s) || wall.contains(s) { continue; } let k = size.len() as u32; let mut q = vec![*s]; id.insert(*s, k); let mut n = 0; while let Some(i) = q.pop() { n += 1; let (x, y) = (i as usize % w, i as usize / w); for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w as u32)), ((i as usize + w) < lab.len(), i + w as u32)] { if ok && lab[j as usize] == r && !wall.contains(&j) && !id.contains_key(&j) { id.insert(j, k); q.push(j); } } } size.push(n); }
    let mut big: Vec<u32> = (0..size.len() as u32).filter(|k| size[*k as usize] >= min).collect(); if big.len() < 2 { return false; } big.sort_by_key(|k| std::cmp::Reverse(size[*k as usize]));
    let mut to = std::collections::HashMap::new(); to.insert(big[0], r); for k in &big[1..] { to.insert(*k, regions.len() as u32); let c = regions[r as usize].clone(); regions.push(c); }
    for i in &px { lab[*i as usize] = id.get(i).and_then(|k| to.get(k)).copied().unwrap_or(NONE); }
    let mut left: Vec<u32> = px.into_iter().filter(|i| lab[*i as usize] == NONE).collect();
    while !left.is_empty() { let mut set = vec![]; for i in &left { let (x, y) = (*i as usize % w, *i as usize / w); for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w as u32)), ((*i as usize + w) < lab.len(), i + w as u32)] { if ok && lab[j as usize] != NONE && to.values().any(|v| *v == lab[j as usize]) { set.push((*i, lab[j as usize])); break; } } } if set.is_empty() { for i in &left { lab[*i as usize] = r; } break; } for (i, v) in set { lab[i as usize] = v; } left.retain(|i| lab[*i as usize] == NONE); }
    true
}

/// خط مفتوح جوه منطقة (كم على الصدر): نمد طرفه لأقرب حد باتجاهه، وإذا انگسمت المنطقة نفصلها.
fn split_open(lab: &mut [u32], regions: &mut Vec<Region>, lines: &[Line], w: usize, h: usize, min: usize, reach: f32, skip: &HashSet<u32>) -> usize {
    let mut cut = 0;
    // المقطع الي جهتيه نفس المنطقة: يمكن يكون ذيل خط طويل (الحد الخارجي يكمل جوه ويصير حد الكم)
    let mut parts: Vec<Line> = vec![]; for l in lines { let n = l.pts.len(); let mut a = 0; while a < n { if l.sides[a].0 != l.sides[a].1 { a += 1; continue; } let mut b = a; while b + 1 < n && l.sides[b + 1] == l.sides[a] { b += 1; } if b > a { parts.push(Line { pts: l.pts[a..=b].to_vec(), sides: l.sides[a..=b].to_vec(), closed: false, color: l.color, free: (a == 0 && l.free.0, b == n - 1 && l.free.1) }); } a = b + 1; } }
    for l in &parts { if l.color.is_some() || l.pts.len() < 2 || !(l.free.0 || l.free.1) { continue; }
        let mut votes: BTreeMap<u32, usize> = BTreeMap::new(); for s in &l.sides { if s.0 == s.1 { *votes.entry(s.0).or_default() += 1; } } let Some((&r0, &n)) = votes.iter().max_by_key(|x| x.1) else { continue }; if n * 3 < l.sides.len() || skip.contains(&r0) || l.len() < reach * if l.free.0 && l.free.1 { 0.3 } else { 0.06 } { continue; }
        // المنطقة يمكن انگصت قبل: ناخذ رقمها الحالي من مكان الخط
        let at = |p: P| -> Option<usize> { if p.0 < 0.0 || p.1 < 0.0 || p.0 >= w as f32 || p.1 >= h as f32 { None } else { Some(p.1 as usize * w + p.0 as usize) } };
        let mid = l.pts[l.pts.len() / 2]; let Some(r) = at((mid[0], mid[1])).map(|i| lab[i]) else { continue }; let mut wall: HashSet<u32> = HashSet::new();
        let mut draw = |a: P, b: P| { let n = ((b.0 - a.0).hypot(b.1 - a.1) * 2.0).ceil().max(1.0) as usize; for k in 0..=n { let u = k as f32 / n as f32; let (x, y) = (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u); for (dx, dy) in [(0.0, 0.0), (0.7, 0.0), (0.0, 0.7)] { if let Some(i) = at((x + dx, y + dy)) { wall.insert(i as u32); } } } };
        for p in l.pts.windows(2) { draw((p[0][0], p[0][1]), (p[1][0], p[1][1])); }
        for (free, e) in [(l.free.0, false), (l.free.1, true)] { let n = l.pts.len(); let get = |k: usize| if e { l.pts[n - 1 - k] } else { l.pts[k] }; let a = get(0); let mut k = 1; while k + 1 < n && (get(k)[0] - a[0]).hypot(get(k)[1] - a[1]) < reach * 0.18 { k += 1; } let b = get(k); let base = (a[1] - b[1]).atan2(a[0] - b[0]); let far = if free { reach } else { reach * 0.14 + 6.0 };
            let mut best: Option<(f32, P)> = None; for q in -7..=7i32 { let ang = q as f32 * 0.085; let (c, s) = ((base + ang).cos(), (base + ang).sin()); let mut d = 1.0; while d < far { let p = (a[0] + c * d, a[1] + s * d); let hit = at(p).is_none_or(|i| lab[i] != r); if hit { let cost = d * (1.0 + 0.9 * ang.abs()); if best.is_none_or(|b| cost < b.0) { best = Some((cost, p)); } break; } d += 1.0; } }
            if let Some((_, p)) = best { draw((a[0], a[1]), p); } }
        let ok = slice(lab, regions, r, &wall, w, min); if ok { cut += 1; } }
    cut
}

struct Ctx<'a> { w: usize, h: usize, lab: Vec<u32>, rg: Vec<Region>, t: Touches, l: &'a [[f32; 3]], ink: &'a [f32], tint: &'a [u32], fig: f32 }
impl Ctx<'_> {
    fn redo(&mut self) { measure(&self.lab, &mut self.rg, self.w, self.l, self.ink, self.tint); self.t = touches(&self.lab, self.w, self.h); }
    fn px(&self, r: &[u32]) -> Vec<P> { let b = r.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, k| { let q = self.rg[*k as usize].bb; [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[2]), b[3].max(q[3])] }); let mut v = vec![]; if r.is_empty() { return v; } for y in b[1] as usize..(b[3] as usize).min(self.h) { for x in b[0] as usize..(b[2] as usize).min(self.w) { if r.contains(&self.lab[y * self.w + x]) { v.push((x as f32, y as f32)); } } } v }
    /// نص گص: كل الي ورا الخط (باتجاه d) يصير منطقة جديدة.
    fn chop(&mut self, r: u32, p: P, d: P) -> Option<u32> { let q: Vec<usize> = self.px(&[r]).into_iter().filter(|a| (a.0 - p.0) * d.0 + (a.1 - p.1) * d.1 > 0.0).map(|a| a.1 as usize * self.w + a.0 as usize).collect(); let n = self.rg[r as usize].area; if q.len() * 20 < n || q.len() * 20 > n * 19 { return None; } let k = self.rg.len() as u32; let c = self.rg[r as usize].clone(); self.rg.push(c); for i in q { self.lab[i] = k; } self.redo(); Some(k) }
    fn solidity(&self, r: &[u32]) -> f32 { let p = self.px(r); if p.len() < 10 { return 1.0; } let mut rows: BTreeMap<i32, (f32, f32)> = BTreeMap::new(); for q in &p { let e = rows.entry(q.1 as i32).or_insert((q.0, q.0)); e.0 = e.0.min(q.0); e.1 = e.1.max(q.0 + 1.0); } let pts: Vec<P> = rows.iter().flat_map(|(y, x)| [(x.0, *y as f32), (x.1, *y as f32), (x.0, *y as f32 + 1.0), (x.1, *y as f32 + 1.0)]).collect(); p.len() as f32 / shape::area(&hull(pts)).abs().max(1.0) }
    /// محيط الشكل على محيط غلافه المحدب: 1 = أملس، أكثر = متعرج.
    fn rough(&self, r: &[u32]) -> f32 { let b = r.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, k| { let q = self.rg[*k as usize].bb; [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[2]), b[3].max(q[3])] }); let mut f = shape::Field::new(b, 2); for q in self.px(r) { f.set(q.0 as i32, q.1 as i32, 1.0); } let o = Opt { smooth: 1.0, ..Default::default() }; let len = |p: &[P]| (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); (a.0 - b.0).hypot(a.1 - b.1) }).sum::<f32>(); let Some(c) = shape::contours(&f).into_iter().max_by(|a, b| shape::area(a).abs().total_cmp(&shape::area(b).abs())) else { return 1.0 }; let c = shape::tidy(&c, &o, 3.0); len(&c) / len(&hull(c.clone())).max(1.0) }
    fn c(&self, r: u32) -> &Region { &self.rg[r as usize] }
    fn color(&self, a: u32, b: u32) -> f32 { de(&self.c(a).color, &self.c(b).color) }
}
fn hull(mut p: Vec<P>) -> Vec<P> { p.sort_by(|a, b| a.partial_cmp(b).unwrap()); let c = |o: P, a: P, b: P| (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0); let half = |it: &mut dyn Iterator<Item = P>| { let mut h: Vec<P> = vec![]; for q in it { while h.len() > 1 && c(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 { h.pop(); } h.push(q); } h.pop(); h }; let mut a = half(&mut p.iter().copied()); a.extend(half(&mut p.iter().rev().copied())); a }
fn wd(b: &[f32; 4]) -> f32 { b[2] - b[0] }
fn ht(b: &[f32; 4]) -> f32 { b[3] - b[1] }

#[derive(Clone, Debug, Default)]
struct Eye { white: Option<u32>, lids: Vec<u32>, pupil: Vec<usize>, dark: Vec<u32>, c: P, size: P }

fn eyes(x: &Ctx, bg: &HashSet<u32>, i: &Ink) -> Vec<Eye> {
    let mut v: Vec<Eye> = vec![]; let low = x.rg.iter().enumerate().filter(|r| !bg.contains(&(r.0 as u32))).fold([f32::MAX, 0.0f32], |a, r| [a[0].min(r.1.bb[1]), a[1].max(r.1.bb[3])]); let lim = low[0] + (low[1] - low[0]) * 0.62;
    let ok = |e: u32, area: f32, c: P| -> bool { let r = x.c(e); let (a, b) = (wd(&r.bb), ht(&r.bb)); !bg.contains(&e) && r.color[0] > 62.0 && (r.color[1].hypot(r.color[2])) < 42.0 && (r.area as f32) < x.fig * 0.13 && area < r.area as f32 * 1.6 && area > r.area as f32 * 0.015 && a / b < 4.0 && b / a < 3.2 && r.area as f32 / (a * b) > 0.4 && c.1 < lim && r.c.1 < lim && (c.0 - r.c.0).abs() < a * 0.75 && (c.1 - r.c.1).abs() < b * 0.95 };
    for (k, b) in i.blobs.iter().enumerate() { let (a, c) = (wd(&b.bb), ht(&b.bb)); if a / c > 2.6 || c / a > 3.2 || b.area / (a * c) < 0.42 { continue; }
        let mut ring: BTreeMap<u32, usize> = BTreeMap::new(); let r = i.width as i32 + 3; for q in b.mask.iter().step_by(3) { let (px, py) = ((*q as usize % x.w) as i32, (*q as usize / x.w) as i32); for (dx, dy) in segment::N8 { let (u, v) = (px + dx * r, py + dy * r); if u < 0 || v < 0 || u >= x.w as i32 || v >= x.h as i32 { continue; } let j = v as usize * x.w + u as usize; if x.ink[j] < 0.4 { *ring.entry(x.lab[j]).or_default() += 1; } } }
        let all: usize = ring.values().sum(); if let Some(e) = ring.iter().filter(|(e, n)| **n * 5 > all && ok(**e, b.area, b.c)).max_by(|p, q| (x.c(*p.0).color[0] + *p.1 as f32 / all as f32 * 40.0).total_cmp(&(x.c(*q.0).color[0] + *q.1 as f32 / all as f32 * 40.0))).map(|e| *e.0) { match v.iter_mut().find(|v| v.white == Some(e)) { Some(o) => o.pupil.push(k), None => v.push(Eye { white: Some(e), pupil: vec![k], ..Default::default() }) } } }
    // بؤبؤ ملون (قزحية): منطقة غامقة محاطة بالأبيض
    for (k, r) in x.rg.iter().enumerate() { let k = k as u32; if bg.contains(&k) || r.color[0] > 58.0 || r.area < 12 { continue; } let ns = near(&x.t, k); let all: f32 = ns.iter().map(|n| n.1.n).sum(); if let Some((e, _)) = ns.iter().filter(|n| n.1.n > all * 0.45 && x.c(n.0).color[0] > r.color[0] + 25.0 && ok(n.0, r.area as f32, r.c)).max_by(|a, b| a.1.n.total_cmp(&b.1.n)) { match v.iter_mut().find(|v| v.white == Some(*e)) { Some(o) => o.dark.push(k), None => v.push(Eye { white: Some(*e), dark: vec![k], ..Default::default() }) } } }
    for e in v.iter_mut() { let r = x.c(e.white.unwrap()); e.c = r.c; e.size = (wd(&r.bb), ht(&r.bb)); }
    // زوج متشابه أحسن من أي شي ثاني
    let mut best: Option<(f32, usize, usize)> = None; for a in 0..v.len() { for b in a + 1..v.len() { let (p, q) = (&v[a], &v[b]); let (sa, sb) = (p.size.0 * p.size.1, q.size.0 * q.size.1); let ratio = sa.max(sb) / sa.min(sb); let (dx, dy) = ((p.c.0 - q.c.0).abs(), (p.c.1 - q.c.1).abs()); let m = p.size.1.max(q.size.1); if ratio > 4.0 || dy > m * 1.1 || dx < p.size.0.min(q.size.0) * 0.4 || dx > (p.size.0 + q.size.0) * 2.6 { continue; } let s = sa.min(sb) / ratio * (1.0 - dy / m * 0.4); if best.is_none_or(|b| s > b.0) { best = Some((s, a, b)); } } }
    if let Some((_, a, b)) = best { return vec![v[a].clone(), v[b].clone()]; }
    if let Some(e) = v.into_iter().max_by(|a, b| (a.size.0 * a.size.1).total_cmp(&(b.size.0 * b.size.1))) { return vec![e]; }
    // عيون نقطتين بدون أبيض
    let mut best: Option<(f32, usize, usize)> = None; for a in 0..i.blobs.len() { for b in a + 1..i.blobs.len() { let (p, q) = (&i.blobs[a], &i.blobs[b]); let ok = |b: &Blob| { let (w, h) = (wd(&b.bb), ht(&b.bb)); w / h < 2.2 && h / w < 2.6 && b.area / (w * h) > 0.6 && b.area < x.fig * 0.03 && b.c.1 < lim && !bg.contains(&b.on) }; if !ok(p) || !ok(q) || p.on != q.on { continue; } let r = p.area.max(q.area) / p.area.min(q.area); let (dx, dy) = ((p.c.0 - q.c.0).abs(), (p.c.1 - q.c.1).abs()); if r > 2.2 || dy > dx * 0.6 || dx > (wd(&p.bb) + wd(&q.bb)) * 5.0 { continue; } let s = p.area.min(q.area) / r; if best.is_none_or(|b| s > b.0) { best = Some((s, a, b)); } } }
    best.map_or(vec![], |(_, a, b)| [a, b].iter().map(|k| { let b = &i.blobs[*k]; Eye { pupil: vec![*k], c: b.c, size: (wd(&b.bb) * 1.6, ht(&b.bb) * 1.6), ..Default::default() } }).collect())
}

/// سلسلة قطع طرف من الجذع للنهاية.
#[derive(Clone, Debug, Default)]
struct Limb { chain: Vec<u32>, cuts: Vec<P>, root: P, tip: P, end: Option<P>, thick: f32 }

pub fn understand(m: &Work, s: &mut Seg, mut i: Ink, o: &Opt) -> Figure {
    let (w, h) = (m.w, m.h); let mut out: Vec<Part> = vec![]; let mut joints: Vec<Joint> = vec![];
    // الخلفية: اللون الغالب على حافة الصورة، والمناطق الي مثله وتلمس الحافة
    let mut edge: BTreeMap<u32, usize> = BTreeMap::new(); for k in (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])) { *edge.entry(s.lab[k]).or_default() += 1; }
    let main = edge.iter().max_by_key(|e| e.1).map_or(0, |e| *e.0); let share = edge[&main] as f32 / (2 * (w + h)) as f32; let bgc = s.regions[main as usize].color;
    let plain = share > 0.45; let mut bg: HashSet<u32> = HashSet::new(); if plain { for (r, n) in &edge { if de(&s.regions[*r as usize].color, &bgc) < 5.0 && (*n > 12 || *r == main) { bg.insert(*r); } } }
    let fig = s.regions.iter().enumerate().filter(|r| !bg.contains(&(r.0 as u32))).map(|r| r.1.area as f32).sum::<f32>().max(1.0);
    // وسخ بالخلفية: نقطة أو خط صغير لوحده بعيد عن الشخصية
    let fb = s.regions.iter().enumerate().filter(|r| !bg.contains(&(r.0 as u32)) && r.1.area as f32 > fig * 0.01).fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, r| { let q = r.1.bb; [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[2]), b[3].max(q[3])] }); let fh = ht(&fb).max(1.0); let away = |c: P| c.0 < fb[0] - fh * 0.04 || c.0 > fb[2] + fh * 0.04 || c.1 < fb[1] - fh * 0.04 || c.1 > fb[3] + fh * 0.04;
    i.dots.retain(|d| !bg.contains(&d.on)); i.lines.retain(|l| !(l.sides.iter().all(|s| bg.contains(&s.0) && bg.contains(&s.1)) && (l.len() < fh * 0.02 || away(l.mid()) && l.len() < fh * 0.06)));
    let mut x = Ctx { w, h, lab: std::mem::take(&mut s.lab), rg: std::mem::take(&mut s.regions), t: Touches::new(), l: &m.lab, ink: &s.ink, tint: &s.tint, fig }; x.redo();
    let mut eye = eyes(&x, &bg, &i); eye.sort_by(|a, b| a.c.0.total_cmp(&b.c.0));
    let mut own: BTreeMap<u32, usize> = BTreeMap::new(); let mut used_blob: BTreeMap<usize, usize> = BTreeMap::new();
    let mut add = |out: &mut Vec<Part>, key: String, name: String, group: &str| -> usize { out.push(Part { key, name, group: group.into(), ..Default::default() }); out.len() - 1 };
    // الوجه: أكثر منطقة تلامس العيون
    for e in eye.iter_mut() { if let Some(wt) = e.white { let r = x.c(wt).clone(); for (k, t) in near(&x.t, wt) { let q = x.c(k); let per: f32 = near(&x.t, k).iter().map(|n| n.1.n).sum(); if bg.contains(&k) || q.color[0] < 18.0 || q.area as f32 > r.area as f32 * 1.7 || t.n < per * 0.2 || q.c.1 > r.c.1 || (q.c.0 - r.c.0).abs() > wd(&r.bb) * 0.35 || wd(&q.bb) < wd(&r.bb) * 0.5 || wd(&q.bb) > wd(&r.bb) * 1.5 { continue; } e.lids.push(k); } } }
    for e in eye.iter_mut() { if let Some(q) = e.white { let b = e.lids.iter().fold(x.c(q).bb, |b, k| { let c = x.c(*k).bb; [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])] }); e.size = (wd(&b), ht(&b)); e.c = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5); } }
    let mine: HashSet<u32> = eye.iter().flat_map(|e| e.white.into_iter().chain(e.lids.iter().copied()).chain(e.dark.iter().copied())).collect();
    let mut sc: BTreeMap<u32, f32> = BTreeMap::new(); for e in &eye { for r in e.white.iter().chain(&e.lids) { for (k, t) in near(&x.t, *r) { if !bg.contains(&k) && !mine.contains(&k) { *sc.entry(k).or_default() += t.n; } } } if e.white.is_none() { for p in &e.pupil { *sc.entry(i.blobs[*p].on).or_default() += 100.0; } } }
    let eb = eye.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, e| [b[0].min(e.c.0 - e.size.0 * 0.5), b[1].min(e.c.1 - e.size.1 * 0.5), b[2].max(e.c.0 + e.size.0 * 0.5), b[3].max(e.c.1 + e.size.1 * 0.5)]);
    // الوجه ينزل جوه العيون (الشعر يلمسها من فوگ بس)
    let face = sc.iter().filter(|(k, _)| x.c(**k).bb[3] > eb[3] + (eb[3] - eb[1]) * 0.15).max_by(|a, b| { let g = |q: (&u32, &f32)| q.1 * (x.c(*q.0).area as f32).sqrt(); g(*a).total_cmp(&g(*b)) }).map(|a| *a.0);
    let es = if eye.is_empty() { 0.0 } else { eye.iter().map(|e| e.size.1.max(e.size.0 * 0.6)).sum::<f32>() / eye.len() as f32 }; let ey = if eye.is_empty() { 0.0 } else { eye.iter().map(|e| e.c.1).sum::<f32>() / eye.len() as f32 }; let ex = if eye.is_empty() { 0.0 } else { eye.iter().map(|e| e.c.0).sum::<f32>() / eye.len() as f32 };
    let mut head: HashSet<u32> = mine.clone(); if let Some(f) = face { head.insert(f);
        loop { let fr = x.c(f).bb; let mut grew = false; for k in 0..x.rg.len() as u32 { let r = x.c(k); if head.contains(&k) || bg.contains(&k) || r.area == 0 || r.c.1 > fr[3] - ht(&fr) * 0.02 || r.bb[1] > x.c(f).c.1 && !(r.bb[0] >= fr[0] && r.bb[2] <= fr[2] && r.bb[3] < fr[3]) || r.bb[3] > fr[3] + ht(&fr) * 0.6 { continue; } if near(&x.t, k).iter().any(|n| head.contains(&n.0) && n.1.n > 3.0) { head.insert(k); grew = true; } } if !grew { break; } } }
    // فتحات بلون الخلفية جوه الشخصية (بين الرجلين): تحت الراس وتلمس أكثر من قطعة أو طولية
    if plain { for k in 0..x.rg.len() as u32 { let r = x.c(k); if !bg.contains(&k) && !head.contains(&k) && de(&r.color, &bgc) < 3.0 && r.c.1 > fb[1] + fh * 0.62 && (r.area as f32) < fig * 0.12 && ht(&r.bb) > wd(&r.bb) * 1.6 { bg.insert(k); } } }
    // أذن موصولة بالوجه بدون خط كامل: نتوء مدور على الجنب يطلع بعملية الفتح (opening)
    if let (Some(f), true) = (face, o.split) { let fr = x.c(f).clone(); let on: Vec<bool> = x.lab.iter().map(|k| *k == f).collect(); let d = super::ink::dist(&on, w, h); let deep = d.iter().copied().fold(0.0f32, f32::max); let rho = deep * 0.42; let core: Vec<bool> = d.iter().map(|v| *v <= rho).collect(); let back = super::ink::dist(&core, w, h); drop(core);
        let res: Vec<bool> = (0..w * h).map(|k| on[k] && back[k] > rho + 1.5).collect(); let mut found = vec![]; for v in super::ink::comps(&res, w, h).1 { let a = v.len() as f32; if a < fr.area as f32 * 0.012 || a > fr.area as f32 * 0.16 { continue; } let bb = v.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, i| { let (x, y) = ((*i as usize % w) as f32, (*i as usize / w) as f32); [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)] }); let c = ((bb[0] + bb[2]) * 0.5, (bb[1] + bb[3]) * 0.5); let fat = v.iter().map(|i| d[*i as usize]).fold(0.0f32, f32::max);
            if !(c.0 < eb[0] || c.0 > eb[2]) || c.1 < eb[1] - es || c.1 > eb[3] + es * 2.2 || fat < rho * 0.42 || ht(&bb) > wd(&bb) * 3.0 || wd(&bb) > ht(&bb) * 2.0 || a < wd(&bb) * ht(&bb) * 0.45 { continue; }
            // الأذن بيها خط جوه أو تلامس الشعر
            let lines = i.lines.iter().filter(|l| { let m = l.mid(); m.0 > bb[0] && m.0 < bb[2] && m.1 > bb[1] && m.1 < bb[3] }).count(); if lines == 0 { continue; } found.push(v); }
        for v in found { let k = x.rg.len() as u32; x.rg.push(fr.clone()); for i in v { x.lab[i as usize] = k; } head.insert(k); } x.redo(); }
    let split = |x: &mut Ctx, skip: &HashSet<u32>| { if o.split { let (mut lab, mut rg) = (std::mem::take(&mut x.lab), std::mem::take(&mut x.rg)); split_open(&mut lab, &mut rg, &i.lines, w, h, (fig * 0.012) as usize, fh * 0.3, skip); x.lab = lab; x.rg = rg; x.redo(); } };
    { let mut skip: HashSet<u32> = head.clone(); skip.extend(&bg); split(&mut x, &skip); }
    // خصل الشعر: خط داخل من الحد بالشعر يمتد ويفصل الخصلة
    if let (Some(f), true) = (face, o.split) { let mut skip: HashSet<u32> = (0..x.rg.len() as u32).filter(|k| !head.contains(k) || mine.contains(k) || *k == f || x.color(*k, f) < 9.0).collect(); skip.extend(&bg); let n0 = x.rg.len() as u32; let (mut lab, mut rg) = (std::mem::take(&mut x.lab), std::mem::take(&mut x.rg)); split_open(&mut lab, &mut rg, &i.lines, w, h, (fig * 0.0015) as usize, fh * 0.13, &skip); x.lab = lab; x.rg = rg; x.redo(); head.extend(n0..x.rg.len() as u32); }
    let side = |x: f32, mid: f32| if x > mid { ("l", "يسار") } else { ("r", "يمين") };
    let mut arms: [Option<Limb>; 2] = [None, None]; let mut legs: [Option<Limb>; 2] = [None, None]; let mut torso = None; let mut neck_r = None; let mut far = [false; 2]; let mut taken: HashSet<u32> = head.clone(); taken.extend(&bg); let mut feet: [Vec<u32>; 2] = [vec![], vec![]]; let mut hands: [Vec<u32>; 2] = [vec![], vec![]]; let mut fork = false;
    if let Some(f) = face { let fr = x.c(f).clone(); let hb = fr.bb; let skin = |x: &Ctx, k: u32| x.color(k, f) < 10.0;
        // الجذع: أكبر قطعة تبدي قرب أسفل الوجه وتمر تحته
        let below: Vec<u32> = (0..x.rg.len() as u32).filter(|k| !taken.contains(k) && x.c(*k).area > 30).collect();
        torso = below.iter().copied().filter(|k| { let r = x.c(*k); r.bb[1] < hb[3] + ht(&hb).min(fh * 0.3) * 0.45 && r.bb[3] > hb[3] + fh * 0.04 && r.bb[0] < hb[2] && r.bb[2] > hb[0] && (r.c.0 - (hb[0] + hb[2]) * 0.5).abs() < wd(&hb) * 0.75 }).max_by(|a, b| { let g = |k: u32| { let r = x.c(k); r.area as f32 * if skin(&x, k) { 0.35 } else { 1.0 } / (1.0 + ((r.bb[1] - hb[3]) / (fh * 0.05)).max(0.0).powi(2)) }; g(*a).total_cmp(&g(*b)) }).filter(|k| x.c(*k).area as f32 > fig * 0.02);
        if let Some(t) = torso { taken.insert(t); let tb = x.c(t).bb; let tc = x.c(t).c;
            neck_r = below.iter().copied().filter(|k| { let r = x.c(*k); !taken.contains(k) && skin(&x, *k) && r.bb[1] < hb[3] + fh * 0.03 && r.c.1 < tb[1] + ht(&tb) * 0.4 && wd(&r.bb) < wd(&hb) * 0.75 && r.bb[0] > tb[0] - 4.0 && r.bb[2] < tb[2] + 4.0 && touch(&x.t, *k, t).is_some() }).max_by_key(|k| x.c(*k).area); if let Some(n) = neck_r { taken.insert(n); }
            // كم ما بيه خط يفصله عن الصدر: إيد عارية طالعة من جوه حافته، نگص من الإبط لفوگ الكتف
            if o.split { for dir in [1.0f32, -1.0] { let tb = x.c(t).bb; let tc = x.c(t).c; let Some((_, c)) = below.iter().copied().filter(|k| !taken.contains(k) && skin(&x, *k) && !skin(&x, t)).filter_map(|k| { let r = x.c(k); let c = touch(&x.t, k, t)?; let side = (r.c.0 - tc.0) * dir; (r.area as f32 > fig * 0.006 && side > wd(&tb) * 0.25 && ht(&r.bb) > wd(&r.bb) * 1.3 && c.bb[1] < r.bb[1] + ht(&r.bb) * 0.12 && r.bb[1] > tb[1] + ht(&tb) * 0.12 && r.bb[1] < tb[1] + ht(&tb) * 0.75).then_some((r.area, (k, c))) }).max_by_key(|v| v.0).map(|v| v.1) else { continue };
                let hem: Vec<P> = { let k = below.iter().copied().filter(|k| !taken.contains(k) && skin(&x, *k)).filter(|k| touch(&x.t, *k, t).is_some_and(|q| q.x == c.x && q.y == c.y)).next(); let Some(k) = k else { continue }; let top = x.c(k).bb[1]; let band = ht(&x.c(k).bb) * 0.1; x.px(&[k]).into_iter().filter(|p| p.1 < top + band).collect() }; if hem.is_empty() { continue; }
                let pit = if dir > 0.0 { hem.iter().map(|p| p.0).fold(f32::MAX, f32::min) } else { hem.iter().map(|p| p.0).fold(0.0, f32::max) }; let low = hem.iter().filter(|p| (p.0 - pit).abs() < 5.0).map(|p| p.1).fold(f32::MAX, f32::min); let mut wall = HashSet::new(); let px = pit - dir * 1.0; for y in tb[1] as usize..((low + 8.0) as usize).min(h) { for q in -1..=1i32 { let u = px + q as f32; if u >= 0.0 && u < w as f32 { wall.insert((y * w + u as usize) as u32); } } }
                let (mut lab, mut rg) = (std::mem::take(&mut x.lab), std::mem::take(&mut x.rg)); let n0 = rg.len(); let main = t; let done = slice(&mut lab, &mut rg, t, &wall, w, (fig * 0.006) as usize); x.lab = lab; x.rg = rg; x.redo(); let _ = main;
                if !done || x.rg.len() != n0 + 1 { continue; } } }
            let below: Vec<u32> = (0..x.rg.len() as u32).filter(|k| x.c(*k).area > 30 && !head.contains(k) && !bg.contains(k)).collect();
            // الأرجل: الي يلامس أسفل الجذع بعرض محترم
            let roots: Vec<u32> = below.iter().copied().filter(|k| !taken.contains(k)).filter(|k| { let r = x.c(*k); r.area as f32 > fig * 0.012 && r.c.1 > tb[3] - ht(&tb) * 0.05 && !(skin(&x, *k) && !skin(&x, t) && (r.c.0 - tc.0).abs() > wd(&tb) * 0.33) && r.bb[1] > tb[1] + ht(&tb) * 0.55 && touch(&x.t, *k, t).is_some_and(|c| c.y > tb[1] + ht(&tb) * 0.75 && wd(&c.bb) > wd(&tb) * 0.16 && c.bb[2] > tb[0] + wd(&tb) * 0.12 && c.bb[0] < tb[2] - wd(&tb) * 0.12) }).collect();
            // حزام أو فراغ بين القميص والبنطلون: أكبر قطعة تبدي عند أسفل الجذع
            let roots = if roots.is_empty() { below.iter().copied().filter(|k| !taken.contains(k)).filter(|k| { let r = x.c(*k); r.area as f32 > fig * 0.05 && (r.bb[1] - tb[3]).abs() < fh * 0.1 && r.bb[3] > tb[3] + fh * 0.12 && r.bb[2] > tb[0] && r.bb[0] < tb[2] && !(skin(&x, *k) && !skin(&x, t) && (r.c.0 - tc.0).abs() > wd(&tb) * 0.4) }).collect() } else { roots };
            let mut lr: Vec<u32> = roots.clone(); lr.sort_by_key(|k| std::cmp::Reverse(x.c(*k).area)); lr.truncate(2);
            if lr.len() == 2 && (x.c(lr[0]).c.0 - x.c(lr[1]).c.0).abs() < wd(&tb) * 0.12 { lr.truncate(1); }
            if lr.len() == 1 { let r = lr[0]; let rb = x.c(r).bb; // تفرع: أول صف من جوه بيه قطعتين
                let mut run: Vec<Option<(f32, f32)>> = vec![]; for y in rb[1] as usize..rb[3] as usize { let mut v: Vec<(usize, usize)> = vec![]; let mut a = None; for q in rb[0] as usize..=(rb[2] as usize).min(w - 1) { let on = x.lab[y * w + q] == r && q < rb[2] as usize; match (on, a) { (true, None) => a = Some(q), (false, Some(b)) => { if (q - b) as f32 > wd(&rb) * 0.1 { v.push((b, q)); } a = None; } _ => {} } } run.push(if v.len() == 2 { Some((v[0].1 as f32, v[1].0 as f32)) } else { None }); }
                let n = run.iter().filter(|r| r.is_some()).count(); if n as f32 > ht(&rb) * 0.22 { if let Some(k) = run.iter().position(|r| r.is_some()) { let g = run[k].unwrap(); let cx = (g.0 + g.1) * 0.5; if let Some(q) = x.chop(r, (cx, 0.0), (1.0, 0.0)) { lr.push(q); fork = true; } } } }
            for r in &lr { taken.insert(*r); }
            // الإيدين قبل نهايات الأرجل: كل جهة تبدي بقطعة تلامس أعلى الجذع
            for sd in 0..2 { let dir = if sd == 0 { 1.0 } else { -1.0 }; let inner = tc.0 + dir * wd(&tb) * 0.18;
                let first = below.iter().copied().chain(x.rg.len().min(below.len()) as u32..0).chain((0..x.rg.len() as u32).filter(|k| !below.contains(k))).filter(|k| !taken.contains(k)).filter(|k| { let r = x.c(*k); r.area as f32 > fig * 0.006 && (r.c.0 - inner) * dir > 0.0 && r.bb[1] < tb[1] + ht(&tb) * 0.5 && ht(&r.bb) > wd(&r.bb) * 0.5 && (touch(&x.t, *k, t).is_some_and(|c| c.n > 6.0 && ht(&c.bb) > ht(&r.bb) * 0.25)) && !(touch(&x.t, *k, f).is_some_and(|c| c.n > ht(&r.bb) * 0.4)) }).max_by(|a, b| { let g = |k: u32| { let r = x.c(k); (r.area as f32).sqrt() - (r.bb[1] - tb[1]).max(0.0) * 1.5 }; g(*a).total_cmp(&g(*b)) });
                let Some(first) = first else { continue }; let mut l = Limb { chain: vec![first], ..Default::default() }; taken.insert(first);
                while l.chain.len() < 5 { let cur = *l.chain.last().unwrap(); let cb = x.c(cur).clone(); let Some((k, c)) = near(&x.t, cur).into_iter().filter(|(k, c)| { let r = x.c(*k); !taken.contains(k) && r.area as f32 > fig * 0.0015 && r.c.1 > cb.c.1 && c.y > cb.c.1 - ht(&cb.bb) * 0.1 && c.n > 4.0 && r.bb[3] > cb.bb[3] - 2.0 }).max_by(|a, b| a.1.n.total_cmp(&b.1.n)) else { break }; taken.insert(k); l.cuts.push((c.x, c.y)); l.chain.push(k); }
                arms[sd] = Some(l); }
            // نهايات الأرجل
            if lr.len() == 2 { let (a, b) = (x.c(lr[0]).c.0, x.c(lr[1]).c.0); let (r, l) = if a > b { (lr[1], lr[0]) } else { (lr[0], lr[1]) }; legs = [Some(Limb { chain: vec![l], ..Default::default() }), Some(Limb { chain: vec![r], ..Default::default() })];
                let low = |k: u32| x.c(k).bb[3]; let mut rest: Vec<u32> = (0..x.rg.len() as u32).filter(|k| !taken.contains(k) && x.c(*k).area > 0 && x.c(*k).c.1 > low(l).min(low(r)) - fh * 0.035).collect(); rest.sort_by_key(|k| std::cmp::Reverse(x.c(*k).area));
                // كل قطعة قدم تروح للرجل الي تلامسها أكثر، والباقي لأقرب قطعة انوزعت
                for _ in 0..4 { rest.retain(|k| { let ns = near(&x.t, *k); let g = |q: &[u32]| ns.iter().filter(|n| q.contains(&n.0)).map(|n| n.1.n).sum::<f32>(); let (p, q) = (g(&[l]) + g(&feet[0]) * 0.8, g(&[r]) + g(&feet[1]) * 0.8); if p.max(q) < 3.0 { return true; } let sd = if (p - q).abs() < p.max(q) * 0.15 { if (x.c(*k).c.0 - x.c(l).bb[0].max(x.c(r).bb[2])) > 0.0 { 0 } else { 1 } } else if p > q { 0 } else { 1 }; feet[sd].push(*k); taken.insert(*k); false }); }
                // نعل طويل: كل قطعة فوگه ومحصورة بعرضه من نفس الحذاء
                for sd in 0..2 { let Some(sole) = feet[sd].iter().copied().filter(|k| wd(&x.c(*k).bb) > ht(&x.c(*k).bb) * 3.0).max_by_key(|k| x.c(*k).area) else { continue }; let sb = x.c(sole).bb; if wd(&sb) < fh * 0.06 { continue; } let q = 1 - sd; let mv: Vec<u32> = feet[q].iter().copied().filter(|k| { let b = x.c(*k).bb; b[0] > sb[0] - 4.0 && b[2] < sb[2] + 4.0 && b[3] < sb[3] + 4.0 }).collect(); if mv.len() == feet[q].len() { continue; } feet[q].retain(|k| !mv.contains(k)); feet[sd].extend(mv); }
            } else if let Some(r) = lr.first() { taken.insert(*r); } // تنورة أو ثوب: تبقى ويا الجذع
            // قياس الأطراف
            let measure = |x: &Ctx, l: &mut Limb, foot: &[u32], out_dir: f32| { let all: Vec<u32> = l.chain.clone(); let top = x.c(l.chain[0]).clone(); let band = (wd(&top.bb) * 0.55).min(ht(&top.bb) * 0.4); let p: Vec<P> = x.px(&[l.chain[0]]).into_iter().filter(|q| q.1 < top.bb[1] + band).collect(); let n = p.len().max(1) as f32; let _ = out_dir; l.root = (p.iter().map(|q| q.0).sum::<f32>() / n, top.bb[1] + band * 0.6);
                let a: Vec<P> = x.px(&all); l.tip = a.iter().copied().max_by(|p, q| ((p.0 - l.root.0).hypot(p.1 - l.root.1)).total_cmp(&((q.0 - l.root.0).hypot(q.1 - l.root.1)))).unwrap_or(l.root); let len = (l.tip.0 - l.root.0).hypot(l.tip.1 - l.root.1).max(1.0); l.thick = a.len() as f32 / len; if !foot.is_empty() { let mut c = (0.0, 0.0, 0.0); for f in foot { for q in &all { if let Some(t) = touch(&x.t, *f, *q) { c.0 += t.x * t.n; c.1 += t.y * t.n; c.2 += t.n; } } } if c.2 > 0.0 { l.end = Some((c.0 / c.2, c.1 / c.2)); } } };
            for sd in 0..2 { let mut extra_h: Vec<u32> = vec![]; if let Some(l) = arms[sd].as_mut() { if let Some(q) = (1..l.chain.len()).find(|q| skin(&x, l.chain[*q]) && !skin(&x, l.chain[*q - 1])) { let mut v = l.chain.split_off(q); l.cuts.truncate(q); let big = (0..v.len()).max_by_key(|k| x.c(v[*k]).area).unwrap(); if x.c(v[big]).area > x.c(v[0]).area * 3 { v.swap(0, big); } l.chain.push(v[0]); extra_h = v[1..].to_vec(); }
                    // أصابع وقطع جلد صغيرة لاصقة بالكف
                    loop { let more: Vec<u32> = (0..x.rg.len() as u32).filter(|k| !taken.contains(k) && x.c(*k).area > 0 && skin(&x, *k) && (x.c(*k).area as f32) < fig * 0.02 && near(&x.t, *k).iter().any(|n| (n.0 == *l.chain.last().unwrap() && skin(&x, n.0) || extra_h.contains(&n.0)) && n.1.n > 5.0)).collect(); if more.is_empty() { break; } taken.extend(&more); extra_h.extend(more); } } 
                if let Some(mut l) = legs[sd].take() { measure(&x, &mut l, &feet[sd], 0.0); legs[sd] = Some(l); }
                if let Some(mut l) = arms[sd].take() { let last = *l.chain.last().unwrap();
                    if l.chain.len() > 1 && skin(&x, last) { measure(&x, &mut l, &[], 0.0); let from = *l.cuts.last().unwrap(); let r = x.c(last).clone(); let long = (l.tip.0 - from.0).hypot(l.tip.1 - from.1);
                        // ساعد وكف قطعة وحدة: الرسغ أنحف مكان بنصها الثاني
                        if (l.chain.len() == 2) && long > (r.area as f32 / long) * 2.6 { let d = ((l.tip.0 - from.0) / long, (l.tip.1 - from.1) / long); let mut rows = vec![0.0f32; long as usize + 2]; for q in x.px(&[last]) { let u = (q.0 - from.0) * d.0 + (q.1 - from.1) * d.1; if u >= 0.0 && (u as usize) < rows.len() { rows[u as usize] += 1.0; } } let sm = |k: usize| rows[k.saturating_sub(3)..(k + 4).min(rows.len())].iter().sum::<f32>(); let (a, b) = ((long * 0.42) as usize, (long * 0.8) as usize); if let Some(k) = (a..b).min_by(|p, q| sm(*p).total_cmp(&sm(*q))) { let p = (from.0 + d.0 * k as f32, from.1 + d.1 * k as f32); let q: Vec<P> = x.px(&[last]).into_iter().filter(|q| ((q.0 - p.0) * d.0 + (q.1 - p.1) * d.1).abs() < 3.0).collect(); let c = if q.is_empty() { p } else { let n = q.len() as f32; (q.iter().map(|v| v.0).sum::<f32>() / n, q.iter().map(|v| v.1).sum::<f32>() / n) }; if let Some(hd) = x.chop(last, p, d) { hands[sd] = vec![hd]; l.end = Some(c); l.tip = l.tip; } } }
                        else { hands[sd] = vec![last]; l.chain.pop(); l.end = l.cuts.pop(); } }
                    let tip = l.tip; let end = l.end; measure(&x, &mut l, &[], 0.0); if end.is_some() { l.end = end; l.tip = if tip.0 != 0.0 { tip } else { l.tip }; let hp = x.px(&hands[sd]); let e = end.unwrap(); if let Some(q) = hp.into_iter().max_by(|p, q| ((p.0 - e.0).hypot(p.1 - e.1)).total_cmp(&((q.0 - e.0).hypot(q.1 - e.1)))) { l.tip = q; } } hands[sd].extend(&extra_h); arms[sd] = Some(l); } }
            if let (Some(a), Some(b)) = (&arms[0], &arms[1]) { let g = |l: &Limb, h: &[u32]| l.chain.iter().chain(h).map(|k| x.c(*k).area as f32).sum::<f32>(); let (p, q) = (g(a, &hands[0]), g(b, &hands[1])); far = [p < q * 0.8, q < p * 0.8]; }
            if let (Some(a), Some(b)) = (&legs[0], &legs[1]) { let _ = (a, b); }
        }
    }
    // ————— بناء الأجزاء بترتيب الرسم (الورا أول)
    let put = |out: &mut Vec<Part>, own: &mut BTreeMap<u32, usize>, p: usize, r: &[u32]| for k in r { own.insert(*k, p); out[p].regions.push(*k); };
    if !plain { let b: Vec<u32> = (0..x.rg.len() as u32).filter(|k| !taken.contains(k) && edge.contains_key(k) && face.is_some()).collect(); if !b.is_empty() { let p = add(&mut out, "background".into(), "الخلفية".into(), "خلفية"); put(&mut out, &mut own, p, &b); taken.extend(b); } }
    let limb = |out: &mut Vec<Part>, own: &mut BTreeMap<u32, usize>, l: &Limb, hand: &[u32], sd: usize, arm: bool, x: &Ctx| { let (s, n) = if sd == 0 { ("l", "يسار") } else { ("r", "يمين") }; let skin = face.map(|f| x.c(f).color);
        let e = out.len(); if !arm && !hand.is_empty() { out.push(Part { key: format!("foot_{s}"), name: format!("قدم {n}"), group: "الأرجل".into(), pivot: l.end, ..Default::default() }); let p = out.len() - 1; let mut v = hand.to_vec(); v.sort_by_key(|k| std::cmp::Reverse(x.c(*k).area)); for k in v { own.insert(k, p); out[p].regions.push(k); } } let _ = e;
        if arm && !hand.is_empty() { out.push(Part { key: format!("hand_{s}"), name: format!("كف {n}"), group: "الإيدين".into(), pivot: l.end, ..Default::default() }); let p = out.len() - 1; for k in hand { own.insert(*k, p); out[p].regions.push(*k); } }
        for (q, k) in l.chain.iter().enumerate().rev() { let bare = skin.is_some_and(|c| de(&x.c(*k).color, &c) < 10.0); let (key, name) = if arm { if q == 0 { (format!("arm_upper_{s}"), if bare { format!("عضد {n}") } else { format!("كم {n}") }) } else { (format!("arm_lower_{s}{}", if q > 1 { format!("_{q}") } else { String::new() }), if bare { format!("ساعد {n}") } else { format!("كم الساعد {n}") }) } } else { (format!("leg_{s}"), format!("رجل {n}")) };
            out.push(Part { key, name, group: if arm { "الإيدين" } else { "الأرجل" }.into(), pivot: Some(if q == 0 { l.root } else { l.cuts[q - 1] }), ..Default::default() }); let p = out.len() - 1; own.insert(*k, p); out[p].regions.push(*k); } };
    for sd in 0..2 { if far[sd] { if let Some(l) = &arms[sd] { limb(&mut out, &mut own, l, &hands[sd], sd, true, &x); } } }
    let lfar = if let (Some(a), Some(b)) = (&legs[0], &legs[1]) { if x.c(a.chain[0]).area < x.c(b.chain[0]).area { 0 } else { 1 } } else { 0 }; for sd in [lfar, 1 - lfar] { if let Some(l) = &legs[sd] { limb(&mut out, &mut own, l, &feet[sd], sd, false, &x); } }
    let neck_p = neck_r.map(|n| { let p = add(&mut out, "neck".into(), "رقبة".into(), "الجذع"); put(&mut out, &mut own, p, &[n]); p });
    let torso_p = torso.map(|t| { let p = add(&mut out, "torso".into(), "جذع".into(), "الجذع"); put(&mut out, &mut own, p, &[t]); let more: Vec<u32> = (0..x.rg.len() as u32).filter(|k| taken.contains(k) && !own.contains_key(k) && !head.contains(k) && !bg.contains(k) && !(0..2).any(|q| arms[q].as_ref().is_some_and(|l| l.chain.contains(k)) || hands[q].contains(k))).collect(); put(&mut out, &mut own, p, &more); p });
    for sd in 0..2 { if !far[sd] { if let Some(l) = &arms[sd] { limb(&mut out, &mut own, l, &hands[sd], sd, true, &x); } } }
    // تفاصيل الجسم الي بقت: كل وحدة ويا جارها الأكثر تلامساً، والي إلها معنى تصير طبقة
    let mut rest: Vec<u32> = (0..x.rg.len() as u32).filter(|k| !own.contains_key(k) && !bg.contains(k) && !head.contains(k) && x.c(*k).area > 0).collect(); rest.sort_by_key(|k| std::cmp::Reverse(x.c(*k).area)); let mut nth = 0;
    for k in rest { let r = x.c(k).clone(); let ns = near(&x.t, k); let host = ns.iter().filter(|n| own.contains_key(&n.0)).max_by(|a, b| a.1.n.total_cmp(&b.1.n)).map(|n| own[&n.0]); let big = r.area as f32 > fig * 0.0025;
        let collar = torso.is_some() && face.is_some_and(|f| r.c.1 < x.c(torso.unwrap()).c.1 && (ns.iter().any(|n| n.0 == f && n.1.n > 5.0) || r.bb[1] < x.c(f).bb[3] + fh * 0.05)) && host == torso_p; let button = host == torso_p && torso_p.is_some() && (r.area as f32) < fig * 0.006 && wd(&r.bb) / ht(&r.bb) < 1.6 && ht(&r.bb) / wd(&r.bb) < 1.6 && ns.len() == 1;
        match host { Some(p) if !big && !button && !collar => put(&mut out, &mut own, p, &[k]), Some(p) => { nth += 1; let long = ht(&r.bb) > wd(&r.bb) * 2.0; let (key, name) = if button { (format!("button_{nth}"), format!("زر {nth}")) } else if collar { if long { ("placket".to_string(), "فتحة القميص".to_string()) } else { let (s, n) = side(r.c.0, x.c(torso.unwrap()).c.0); (format!("collar_{s}"), format!("ياقة {n}")) } } else { (format!("detail_{nth}"), format!("تفصيل {nth} ({})", out[p].name)) }; let g = out[p].group.clone(); let q = add(&mut out, key, name, &g); put(&mut out, &mut own, q, &[k]); }
            None => { nth += 1; let q = add(&mut out, format!("piece_{nth}"), format!("جزء {nth}"), "أجزاء"); put(&mut out, &mut own, q, &[k]); } } }
    // ————— الراس
    let mut hair_p = None; let mut face_p = None; let mut nose_p = None; let mut mouth_p = None; let mut eye_p: Vec<[Option<usize>; 3]> = vec![];
    if let Some(f) = face { let fr = x.c(f).clone(); let p = add(&mut out, "head".into(), "وجه".into(), "الراس"); face_p = Some(p); put(&mut out, &mut own, p, &[f]);
        let mut left: Vec<u32> = head.iter().copied().filter(|k| *k != f && !mine.contains(k)).collect(); left.sort_by_key(|k| (std::cmp::Reverse(x.c(*k).area), *k));
        let (mut ears, mut tops, mut inner) = (vec![], vec![], vec![]);
        for k in left { let r = x.c(k); if x.color(k, f) < 9.0 && (r.area as f32) < fr.area as f32 * 0.2 && ((r.c.0 < eb[0] || r.c.0 > eb[2]) && r.c.1 > fr.bb[1]) { ears.push(k); } else if r.bb[1] > ey - es * 0.3 && r.bb[0] >= fr.bb[0] && r.bb[2] <= fr.bb[2] && r.bb[3] <= fr.bb[3] && r.c.0 > eb[0] - es && r.c.0 < eb[2] + es { inner.push(k); } else { tops.push(k); } }
        for k in ears { let (s, n) = side(x.c(k).c.0, fr.c.0); match out.iter().position(|p| p.key == format!("ear_{s}")) { Some(p) => put(&mut out, &mut own, p, &[k]), None => { let p = add(&mut out, format!("ear_{s}"), format!("أذن {n}"), "الراس"); put(&mut out, &mut own, p, &[k]); } } }
        for k in inner { let r = x.c(k); let nose = x.color(k, f) < 25.0 && r.c.1 < ey + es * 1.8 && r.c.0 > eb[0] && r.c.0 < eb[2]; let sl = if nose { &mut nose_p } else { &mut mouth_p }; let p = *sl.get_or_insert_with(|| if nose { add(&mut out, "nose".into(), "أنف".into(), "الراس") } else { add(&mut out, "mouth".into(), "فم".into(), "الراس") }); put(&mut out, &mut own, p, &[k]); }
        for (n, e) in eye.iter().enumerate() { let (s, a) = if eye.len() == 1 { side(e.c.0, fr.c.0) } else if n == 1 { ("l", "يسار") } else { ("r", "يمين") }; let mut v = [None; 3];
            if let Some(q) = e.white { let p = add(&mut out, format!("eye_{s}"), format!("عين {a}"), "العيون"); put(&mut out, &mut own, p, &[q]); v[0] = Some(p); }
            let p = add(&mut out, format!("pupil_{s}"), format!("بؤبؤ {a}"), "العيون"); put(&mut out, &mut own, p, &e.dark); for b in &e.pupil { used_blob.insert(*b, p); } v[1] = Some(p); out[p].pivot = Some(e.c);
            if !e.lids.is_empty() { let p = add(&mut out, format!("eyelid_{s}"), format!("جفن {a}"), "العيون"); put(&mut out, &mut own, p, &e.lids); v[2] = Some(p); } eye_p.push(v); }
        // فوگ: قطع متلامسة بلون قريب = شعر أو قبعة. القبعة شكلها محدب والشعر متعرج
        while let Some(k) = tops.first().copied() { let mut g = vec![k]; let mut at = 0; tops.remove(0); while at < g.len() { let c = g[at]; at += 1; tops.retain(|t| { let ok = x.color(*t, k) < 10.0 && touch(&x.t, *t, c).is_some(); if ok { g.push(*t); } !ok }); }
            let area: usize = g.iter().map(|k| x.c(*k).area).sum(); let bb = x.c(k).bb; if (area as f32) < fr.area as f32 * 0.02 { let p = near(&x.t, k).iter().filter(|n| own.contains_key(&n.0)).max_by(|a, b| a.1.n.total_cmp(&b.1.n)).map_or(p, |n| own[&n.0]); put(&mut out, &mut own, p, &g); continue; }
            let (sol, rough) = (x.solidity(&g), x.rough(&g)); let hat = (sol > 0.93 || sol > 0.74 && rough < 1.09) && bb[1] < fr.bb[1] + ht(&fr.bb) * 0.1 && wd(&bb) > wd(&fr.bb) * 0.4; let q = if hat { add(&mut out, "hat".into(), "قبعة".into(), "الراس") } else if let Some(q) = hair_p { q } else { let q = add(&mut out, "hair".into(), "شعر".into(), "الراس"); hair_p = Some(q); q }; if hat { put(&mut out, &mut own, q, &g); } else { put(&mut out, &mut own, q, &g[..1]); for k in &g[1..] { if (x.c(*k).area as f32) < fig * 0.0012 { put(&mut out, &mut own, q, &[*k]); } else { let n = out.iter().filter(|p| p.key.starts_with("hair_lock")).count() + 1; let p = add(&mut out, format!("hair_lock_{n}"), format!("خصلة شعر {n}"), "الراس"); put(&mut out, &mut own, p, &[*k]); } } } }
    }
    // ————— الأشكال السودة
    for k in 0..i.blobs.len() { if used_blob.contains_key(&k) { continue; } let b = &i.blobs[k]; let mut to = own.get(&b.on).copied();
        if face_p.is_some() { let (a, c) = (wd(&b.bb), ht(&b.bb)); let over = eye.iter().enumerate().find(|(_, e)| (b.c.0 - e.c.0).abs() < e.size.0 * 0.8 && b.c.1 < e.c.1 - e.size.1 * 0.2 && b.c.1 > e.c.1 - es * 2.4); let onface = b.on == face.unwrap() || own.get(&b.on).is_some_and(|p| out[*p].group == "الراس" || out[*p].group == "العيون");
            if let Some((n, e)) = over.filter(|_| a > c * 1.3 && onface && a < es * 3.0) { let (s, t) = if eye.len() == 1 { side(e.c.0, x.c(face.unwrap()).c.0) } else if n == 1 { ("l", "يسار") } else { ("r", "يمين") }; let key = format!("eyebrow_{s}"); to = Some(out.iter().position(|p| p.key == key).unwrap_or_else(|| add(&mut out, key, format!("حاجب {t}"), "الراس"))); }
            else if b.area > x.c(face.unwrap()).area as f32 * 0.05 && b.c.1 < ey && b.bb[1] < eb[1] { let q = *hair_p.get_or_insert_with(|| add(&mut out, "hair".into(), "شعر".into(), "الراس")); to = Some(q); }
            else if onface && b.on == face.unwrap() && b.c.1 > ey + es * 0.3 { let nose = b.c.1 < ey + es * 1.2 && (b.c.0 - ex).abs() < es && a < es; let sl = if nose { &mut nose_p } else { &mut mouth_p }; to = Some(*sl.get_or_insert_with(|| if nose { add(&mut out, "nose".into(), "أنف".into(), "الراس") } else { add(&mut out, "mouth".into(), "فم".into(), "الراس") })); } }
        // الشكل ينرسم بعد كل منطقة تلامسه (لمعة صغيرة جوه البؤبؤ ما تغطيه)
        if let Some(t) = to { let mut v: BTreeMap<usize, usize> = BTreeMap::new(); for q in &b.mask { if let Some(p) = own.get(&x.lab[*q as usize]) { *v.entry(*p).or_default() += 1; } } if let Some(hi) = v.iter().filter(|e| *e.1 * 25 > b.mask.len()).map(|e| *e.0).max() { if hi > t && out[t].group == out[hi].group { to = Some(hi); } } }
        let to = to.unwrap_or_else(|| { let q = near_part(&x, &own, b.c).unwrap_or(0); if out.is_empty() { add(&mut out, "piece".into(), "جزء".into(), "أجزاء") } else { q } }); used_blob.insert(k, to); }
    for (k, b) in std::mem::take(&mut i.blobs).into_iter().enumerate() { if let Some(p) = used_blob.get(&k) { out[*p].blobs.push(b); } }
    // ————— الخطوط
    // الخطوط قيست جوانبها قبل القص: نعيد قياسها من الخريطة الجديدة
    for l in i.lines.iter_mut() { let n = l.pts.len(); for k in 0..n { let (a, b) = (l.pts[k.saturating_sub(1)], l.pts[(k + 1).min(n - 1)]); let t = (b[0] - a[0], b[1] - a[1]); let q = t.0.hypot(t.1).max(1e-3); let nn = (-t.1 / q, t.0 / q); let d = l.pts[k][2] * 0.5 + 2.0; let g = |s: f32| { let (u, v) = ((l.pts[k][0] + nn.0 * s).clamp(0.0, w as f32 - 1.0) as usize, (l.pts[k][1] + nn.1 * s).clamp(0.0, h as f32 - 1.0) as usize); x.lab[v * w + u] }; l.sides[k] = (g(d), g(-d)); } }
    let mut left = vec![];
    if let (Some(f), Some(_)) = (face, face_p) { let fr = x.c(f).clone(); let white: HashSet<u32> = eye.iter().flat_map(|e| e.white.into_iter().chain(e.lids.iter().copied())).collect(); let both = |l: &Line| l.sides.iter().filter(|s| s.0 == f && s.1 == f).count() as f32 / l.sides.len().max(1) as f32; let inface = |l: &Line| l.color.is_none() && l.sides.iter().filter(|s| (s.0 == f || white.contains(&s.0)) && (s.1 == f || white.contains(&s.1))).count() * 10 > l.sides.len() * 7;
        // الفم: أوطى خط عرضه أكبر من ارتفاعه جوه العيون
        let mouth = i.lines.iter().enumerate().filter(|(_, l)| { let b = l.bb(); both(l) > 0.6 && wd(&b) > ht(&b) * 1.7 && wd(&b) > es * 0.3 && l.mid().1 > ey + es * 0.35 && l.mid().1 < fr.bb[3] - ht(&fr.bb) * 0.03 }).max_by(|a, b| { let g = |l: &Line| wd(&l.bb()) + l.mid().1 * 0.35; g(a.1).total_cmp(&g(b.1)) }).map(|a| (a.0, a.1.mid().1));
        let hulls: Vec<Vec<P>> = eye.iter().filter_map(|e| e.white.map(|q| { let mut r = vec![q]; r.extend(&e.lids); hull(x.px(&r).into_iter().step_by(3).collect()) })).collect();
        for (k, l) in std::mem::take(&mut i.lines).into_iter().enumerate() {
            if !inface(&l) { left.push(l); continue; } let c = l.mid(); let b = l.bb();
            if mouth.is_some_and(|m| m.0 == k) { let p = *mouth_p.get_or_insert_with(|| add(&mut out, "mouth".into(), "فم".into(), "الراس")); out[p].lines.push(l); continue; }
            // خط يدخل جوه شكل العين مو حدها: أنف فوگ العين
            let dig = l.pts.iter().filter(|p| hulls.iter().any(|h| h.len() > 2 && crate::geom::point_in_polygon(p[0], p[1], h) && (0..h.len()).all(|i| crate::geom::seg_dist2(p[0], p[1], h[i].0, h[i].1, h[(i + 1) % h.len()].0, h[(i + 1) % h.len()].1).0.sqrt() > i_width(l.width()) * 1.6))).count() as f32 / l.pts.len() as f32;
            let zone = c.0 > eb[0] && c.0 < eb[2] && c.1 > ey - es * 0.35 && c.1 < mouth.map_or(ey + es * 1.8, |m| m.1) && l.len() < es * 4.5; let f2 = both(&l);
            if zone && (f2 > 0.55 || f2 > 0.12 && dig > 0.12) && (l.free.0 || l.free.1) { let p = *nose_p.get_or_insert_with(|| add(&mut out, "nose".into(), "أنف".into(), "الراس")); out[p].lines.push(l); continue; }
            if f2 < 0.5 { left.push(l); continue; }
            let up = c.1 < ey - es * 0.35; let (key, name) = if up && wd(&b) > ht(&b) && l.len() > es * 0.4 { let (s, n) = side(c.0, ex); (format!("eyebrow_{s}"), format!("حاجب {n}")) } else if l.len() > es * 0.8 { ("cheek".to_string(), "خد".to_string()) } else { ("face_lines".to_string(), "خطوط الوجه".to_string()) };
            let p = out.iter().position(|p| p.key == key).unwrap_or_else(|| add(&mut out, key, name, "الراس")); out[p].lines.push(l); }
    } else { left = std::mem::take(&mut i.lines); }
    // رقعة جلد جوه خط الأنف حتى إذا تحرك يغطي الي وراه
    if let (Some(p), Some(f)) = (nose_p, face) { let c = x.c(f).color; let mut add_f = vec![]; for l in &out[p].lines { let q: Vec<P> = l.pts.iter().map(|p| (p[0], p[1])).collect(); let a = shape::area(&q).abs(); if q.len() < 4 || a < l.len() * l.len() * 0.05 { continue; } let (b, mut n, mut ok) = (l.bb(), 0, 0); for y in b[1] as i32..b[3] as i32 { for u in b[0] as i32..b[2] as i32 { if u >= 0 && y >= 0 && (u as usize) < w && (y as usize) < h && crate::geom::point_in_polygon(u as f32, y as f32, &q) { n += 1; let j = y as usize * w + u as usize; ok += (x.lab[j] == f || x.ink[j] > 0.3) as i32; } } } if n > 8 && ok * 100 >= n * 97 { add_f.push((q, c)); } } out[p].fills.extend(add_f); }
    // كل خط يروح للجزء الي فوگ من جهتيه؛ وإذا تغير الجزء على طوله ينگص هناك
    for l in left { let who: Vec<Option<usize>> = l.sides.iter().map(|s| { let (a, b) = (own.get(&s.0).copied(), own.get(&s.1).copied()); match (a, b) { (Some(a), Some(b)) => Some(a.max(b)), (a, b) => a.or(b) } }).collect(); let mut who = who; let n = who.len();
        // الحد المشترك بين جزئين منفصلين: الوراني ياخذ نسخة مخفية جوه، حتى إذا ابتعد الي فوگه يبقى محدد
        let solid = |k: &str| ["arm", "hand", "leg", "foot", "neck", "torso", "head"].iter().any(|p| k.starts_with(p)); let low: Vec<Option<usize>> = l.sides.iter().map(|s| { let (a, b) = (*own.get(&s.0)?, *own.get(&s.1)?); let (lo, hi) = (a.min(b), a.max(b)); (a != b && solid(&out[lo].key) && solid(&out[hi].key) && !(linked(&out[lo].key, &out[hi].key) && !(out[lo].key == "torso" || out[hi].key == "torso") || linked(&out[lo].key, &out[hi].key) && !(out[lo].key.starts_with("arm") || out[hi].key.starts_with("arm")))).then_some(lo) }).collect();
        let mut a = 0; while a < n { let Some(p) = low[a] else { a += 1; continue; }; let mut b = a; while b + 1 < n && low[b + 1] == Some(p) { b += 1; } if b > a { out[p].lines.push(Line { pts: l.pts[a..=b].to_vec(), sides: l.sides[a..=b].to_vec(), closed: false, color: l.color, free: (false, false) }); } a = b + 1; }
        // ثغرات قصيرة تاخذ جزء الي حواليها
        for k in 0..n { if who[k].is_none() { who[k] = (1..n).find_map(|d| (k >= d).then(|| who[k - d]).flatten().or_else(|| (k + d < n).then(|| who[k + d]).flatten())); } }
        let total = l.len(); let small = (total * 0.12).min(i.width * 4.0); let mut runs: Vec<(usize, usize, usize)> = vec![]; for k in 0..n { let p = who[k].or_else(|| near_part(&x, &own, l.mid())); let Some(p) = p else { continue }; match runs.last_mut() { Some(r) if r.2 == p => r.1 = k, _ => runs.push((k, k, p)) } }
        let len = |a: usize, b: usize| (a..b).map(|k| (l.pts[k + 1][0] - l.pts[k][0]).hypot(l.pts[k + 1][1] - l.pts[k][1])).sum::<f32>();
        while runs.len() > 1 { let Some(k) = (0..runs.len()).filter(|k| len(runs[*k].0, runs[*k].1) < small).min_by(|a, b| len(runs[*a].0, runs[*a].1).total_cmp(&len(runs[*b].0, runs[*b].1))) else { break }; let r = runs.remove(k); if k > 0 { runs[k - 1].1 = r.1; if k < runs.len() && runs[k].2 == runs[k - 1].2 { runs[k - 1].1 = runs[k].1; runs.remove(k); } } else { runs[0].0 = r.0; } }
        if runs.is_empty() { continue; } let c = runs.len(); for (k, r) in runs.into_iter().enumerate() { let e = if k + 1 < c { (r.1 + 1).min(n - 1) } else { r.1 }; if e <= r.0 { continue; } out[r.2].lines.push(Line { pts: l.pts[r.0..=e].to_vec(), sides: l.sides[r.0..=e].to_vec(), closed: l.closed && c == 1, color: l.color, free: (l.free.0 && k == 0, l.free.1 && k + 1 == c) }); } }
    // نقاط
    let dots = std::mem::take(&mut i.dots); for d in dots { let p = if Some(d.on) == face { out.iter().position(|p| p.key == "dots").unwrap_or_else(|| add(&mut out, "dots".into(), "نقاط الوجه".into(), "الراس")) } else { own.get(&d.on).copied().or_else(|| near_part(&x, &own, d.c)).unwrap_or(0) }; if p < out.len() { out[p].dots.push(d); } }
    // ————— المفاصل
    let mut j = |name: &'static str, at: P, sure: f32| joints.push(Joint { name, at, sure });
    if let (Some(f), Some(t)) = (face, torso) { let (fr, tr) = (x.c(f).clone(), x.c(t).clone()); let top = head.iter().map(|k| x.c(*k).bb[1]).fold(fr.bb[1], f32::min); j("head", (fr.c.0, top), 0.9);
        let nk = match neck_r { Some(n) => { let c = touch(&x.t, n, f).map(|c| (c.x, c.y)); let r = x.c(n); (c.unwrap_or((r.c.0, r.bb[1])), 0.95) } None => { let _ = &tr; let v: Vec<P> = x.px(&[f]).into_iter().filter(|p| p.1 > fr.bb[3] - ht(&fr.bb) * 0.09).collect(); let n = v.len().max(1) as f32; ((v.iter().map(|p| p.0).sum::<f32>() / n, fr.bb[3] - ht(&fr.bb) * 0.06), if touch(&x.t, f, t).is_some() { 0.8 } else { 0.6 }) } }; j("neck", nk.0, nk.1);
        let hip = legs[0].as_ref().zip(legs[1].as_ref()).map(|(a, b)| (((a.root.0 + b.root.0) * 0.5, tr.bb[3] - ht(&tr.bb) * 0.04), 0.9)).unwrap_or(((tr.c.0, tr.bb[3] - ht(&tr.bb) * 0.1), 0.6)); j("hip", hip.0, hip.1);
        for sd in 0..2 { if let Some(l) = &arms[sd] { let e = l.end.unwrap_or(l.tip); let sure = if l.end.is_some() { 0.9 } else { 0.5 }; let all: Vec<u32> = l.chain.clone(); let el = elbow(&x, l, &all, e); let nm = if sd == 0 { ["shoulder_l", "elbow_l", "wrist_l", "hand_l"] } else { ["shoulder_r", "elbow_r", "wrist_r", "hand_r"] }; j(nm[0], l.root, 0.9); j(nm[1], el.0, el.1); if l.end.is_some() { j(nm[2], e, sure); } j(nm[3], l.tip, sure); }
            if let Some(l) = &legs[sd] { let e = l.end.unwrap_or(l.tip); let all = l.chain.clone(); let nm = if sd == 0 { ["thigh_l", "knee_l", "foot_l"] } else { ["thigh_r", "knee_r", "foot_r"] }; let kn = elbow(&x, l, &all, e); j(nm[0], l.root, if fork { 0.75 } else { 0.9 }); j(nm[1], kn.0, 0.65); j(nm[2], e, if l.end.is_some() { 0.9 } else { 0.5 }); } } }
    // امتداد مخفي عند كل مفصل: الجزء الي جوه يكمل تحت الي فوگه
    let ts: Vec<((u32, u32), Touch)> = x.t.iter().map(|(k, v)| (*k, *v)).collect(); let mut seen: HashSet<(usize, usize)> = HashSet::new();
    for ((a, b), c) in ts { let (Some(pa), Some(pb)) = (own.get(&a).copied(), own.get(&b).copied()) else { continue }; if pa == pb || !linked(&out[pa].key, &out[pb].key) { continue; } let (lo, r, hi, q) = if pa < pb { (pa, a, pb, b) } else { (pb, b, pa, a) }; let arm = [pa, pb].iter().find(|p| out[**p].key.starts_with("arm_upper")).copied().filter(|_| pa == torso_p.unwrap_or(usize::MAX) || pb == torso_p.unwrap_or(usize::MAX));
        if let Some(l) = arm.and_then(|p| arms[if out[p].key.ends_with("_l") { 0 } else { 1 }].as_ref()) { if seen.insert((lo, hi)) { let rad = l.thick * 0.5; out[lo].extra.push((r, l.root, rad)); if x.color(a, b) < 4.0 && out[hi].key.starts_with("arm") { out[hi].extra.push((q, l.root, rad)); } } continue; }
        let rad = (wd(&c.bb).hypot(ht(&c.bb)) * 0.5).min(fh * 0.09).max(4.0); out[lo].extra.push((r, (c.x, c.y), rad)); }
    for p in out.iter_mut() { if p.pivot.is_none() { let at = |n: &str| joints.iter().find(|j| j.name == n).map(|j| j.at); p.pivot = match p.group.as_str() { "الراس" | "العيون" => at("neck"), "الجذع" => at("hip"), _ => None }; } }
    let _ = neck_p; let (lab, regions) = (std::mem::take(&mut x.lab), std::mem::take(&mut x.rg)); drop(x); s.lab = lab; s.regions = regions;
    Figure { parts: out, joints, bg: if m.clear { Some(lab_white()) } else if plain { Some(bgc) } else { None }, face: face.is_some(), ..Default::default() }
}
fn lab_white() -> [f32; 3] { lab([255.0; 3]) }
fn i_width(w: f32) -> f32 { w.max(1.0) }
/// جزئين بيناتهم مفصل حقيقي (مو بس متجاورين بالصورة).
fn linked(a: &str, b: &str) -> bool {
    let side = |k: &str| if k.contains("_l") && !k.contains("_r") { 1 } else if k.contains("_r") { 2 } else { 0 }; let is = |p: &str, q: &str| a.starts_with(p) && b.starts_with(q) || b.starts_with(p) && a.starts_with(q); let same = side(&a.replacen("leg_", "g_", 1).replacen("arm_lower", "arm_w", 1)) == side(&b.replacen("leg_", "g_", 1).replacen("arm_lower", "arm_w", 1));
    is("torso", "arm_upper") || is("torso", "leg") || is("torso", "neck") || is("neck", "head") || same && (is("arm", "arm") || is("arm", "hand") || is("leg", "foot"))
}
/// نص الطرف: وسط العرض عند نص المسافة، أو مكان تلامس قطعتين إذا هو أصلاً بالنص.
fn elbow(x: &Ctx, l: &Limb, all: &[u32], end: P) -> (P, f32) {
    let d = (end.0 - l.root.0, end.1 - l.root.1); let n = (d.0 * d.0 + d.1 * d.1).max(1.0); let at = |p: P| ((p.0 - l.root.0) * d.0 + (p.1 - l.root.1) * d.1) / n; let t = l.cuts.iter().map(|c| at(*c)).find(|t| (0.42..0.62).contains(t)); let sure = if t.is_some() { 0.9 } else { 0.7 }; let t = t.unwrap_or(0.5);
    let v: Vec<P> = x.px(all).into_iter().filter(|p| (at(*p) - t).abs() < 0.025).collect(); if v.is_empty() { return ((l.root.0 + d.0 * t, l.root.1 + d.1 * t), 0.5); } let k = v.len() as f32; ((v.iter().map(|p| p.0).sum::<f32>() / k, v.iter().map(|p| p.1).sum::<f32>() / k), sure)
}
fn near_part(x: &Ctx, own: &BTreeMap<u32, usize>, c: P) -> Option<usize> { (1..(x.w.max(x.h) / 3) as i32).step_by(4).find_map(|r| (0..24).find_map(|k| { let a = k as f32 * 0.2618; let (u, v) = (c.0 + a.cos() * r as f32, c.1 + a.sin() * r as f32); if u < 0.0 || v < 0.0 || u >= x.w as f32 || v >= x.h as f32 { return None; } own.get(&x.lab[v as usize * x.w + u as usize]).copied() })) }

/// اسم ومجموعة نوع جزء، لتصحيح المستخدم.
pub fn kind(key: &str) -> Option<(String, &'static str)> {
    let (base, side) = match key.rsplit_once('_') { Some((b, "l")) => (b, " يسار"), Some((b, "r")) => (b, " يمين"), _ => (key, "") };
    let (n, g) = match base { "head" => ("وجه", "الراس"), "hair" => ("شعر", "الراس"), "hat" => ("قبعة", "الراس"), "nose" => ("أنف", "الراس"), "mouth" => ("فم", "الراس"), "neck" => ("رقبة", "الجذع"), "torso" => ("جذع", "الجذع"), "detail" => ("تفصيل ملابس", "الجذع"), "piece" => ("جزء", "أجزاء"), "background" => ("الخلفية", "خلفية"),
        _ if side.is_empty() => return None, "ear" => ("أذن", "الراس"), "eyebrow" => ("حاجب", "الراس"), "eye" => ("عين", "العيون"), "pupil" => ("بؤبؤ", "العيون"), "eyelid" => ("جفن", "العيون"), "arm_upper" => ("عضد", "الإيدين"), "arm_lower" => ("ساعد", "الإيدين"), "hand" => ("كف", "الإيدين"), "leg" => ("رجل", "الأرجل"), "foot" => ("قدم", "الأرجل"), _ => return None };
    Some((format!("{n}{side}"), g))
}
