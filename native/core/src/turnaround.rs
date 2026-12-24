//! لفّة الشخصية 360: رسمة من جدام ورسمة من الجنب (والظهر إذا موجود)، والمحرك يحسب كل الزوايا بينهم.
//! كل قطعة تنقرا مثل جسم: عرضها من الأمام وعمقها من الجنب. الملامح (عين، حلگ، زر) ملزوگة على سطح
//! القطعة الي وراها، فتلف وياها وتختفي من تصير على الجهة البعيدة.
use crate::model::*;
use crate::strokeops::{align_direction, match_closed, resample};
use std::f32::consts::PI;

const STEPS: usize = 12;

/// رسمة خط بمرجعه: المركز بالنسبة لمحور الشخصية، ونص العرض.
#[derive(Clone)]
struct Shape { s: Stroke, c: (f32, f32), h: (f32, f32), rank: f32, layer: Id, name: String }
#[derive(Clone)]
struct Item { f: Option<usize>, s: Option<usize>, b: Option<usize>, twin: bool }

fn bbox(p: &[Pt]) -> [f32; 4] { p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]) }

/// خطوط الطبقات بمحور الشخصية: x من نصها، والمقاس مرتب حتى الأمام والجنب نفس الطول.
fn gather(doc: &Document, layers: &[Id], fit: Option<[f32; 3]>, flip: bool) -> Result<(Vec<Shape>, [f32; 3]), String> {
    let mut all = vec![];
    for l in doc.layers.iter().filter(|l| layers.contains(&l.id)) {
        for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) { if s.points.len() > 1 { all.push((l.id, l.name.clone(), s.clone())); } }
    }
    if all.is_empty() { return Err("ما بيها رسم بالخطوط. ارسمها بريشة أو استورد رسم متجه.".into()); }
    let b = all.iter().map(|x| bbox(&x.2.points)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
    let big = all.iter().map(|x| bbox(&x.2.points)).max_by(|a, b| ((a[2] - a[0]) * (a[3] - a[1])).total_cmp(&((b[2] - b[0]) * (b[3] - b[1])))).unwrap();
    let me = [(big[0] + big[2]) * 0.5, b[1], (b[3] - b[1]).max(1.0)];
    let to = fit.unwrap_or(me); let k = to[2] / me[2];
    let n = all.len() as f32;
    Ok((all.into_iter().enumerate().map(|(i, (layer, name, mut s))| {
        for p in &mut s.points { p.x = (p.x - me[0]) * k * if flip { -1.0 } else { 1.0 }; p.y = (p.y - me[1]) * k + to[1]; }
        let q = bbox(&s.points);
        Shape { c: ((q[0] + q[2]) * 0.5, (q[1] + q[3]) * 0.5), h: ((q[2] - q[0]) * 0.5, (q[3] - q[1]) * 0.5), rank: i as f32 / n, s, layer, name }
    }).collect(), me))
}

fn hue(a: Option<u32>, b: Option<u32>) -> f32 {
    match (a, b) {
        (Some(a), Some(b)) => (0..3).map(|k| ((a >> (k * 8) & 255) as f32 - (b >> (k * 8) & 255) as f32).abs()).sum::<f32>() / 765.0,
        (None, None) => 0.0, _ => 1.0,
    }
}
/// شگد خطين مو نفس القطعة: لون، ارتفاع، طول، وشكل مغلق.
fn unlike(a: &Shape, b: &Shape, tall: f32) -> f32 {
    let area = |s: &Shape| (s.h.0.max(1.0) * s.h.1.max(1.0)).ln();
    3.0 * hue(a.s.fill, b.s.fill) + 0.7 * hue(Some(a.s.color), Some(b.s.color)) + 6.0 * (a.c.1 - b.c.1).abs() / tall + 4.0 * (a.h.1 - b.h.1).abs() / tall
        + 0.22 * (area(a) - area(b)).abs() + if (a.s.closed || a.s.fill.is_some()) != (b.s.closed || b.s.fill.is_some()) { 0.8 } else { 0.0 }
        - if a.name == b.name && a.name.chars().any(|c| c.is_alphabetic()) && a.layer != b.layer { 0.25 } else { 0.0 }
}
fn pair(a: &[Shape], b: &[Shape], tall: f32, max: f32) -> Vec<(usize, usize)> {
    let mut all: Vec<(f32, usize, usize)> = (0..a.len()).flat_map(|i| (0..b.len()).map(move |j| (i, j))).map(|(i, j)| (unlike(&a[i], &b[j], tall), i, j)).filter(|x| x.0 < max).collect();
    all.sort_by(|x, y| x.0.total_cmp(&y.0));
    let (mut ua, mut ub, mut out) = (vec![false; a.len()], vec![false; b.len()], vec![]);
    for (_, i, j) in all { if !ua[i] && !ub[j] { ua[i] = true; ub[j] = true; out.push((i, j)); } }
    out
}
fn mirrored(s: &Shape) -> Shape { let mut s = s.clone(); s.c.0 = -s.c.0; for p in &mut s.s.points { p.x = -p.x; } s }
/// نقاط b مرتبة مثل نقاط a (الاثنين حول مركزهم).
fn follow(a: &[Pt], b: &[Pt], closed: bool) -> Vec<Pt> { if closed { match_closed(a, b, a.len()).1 } else { resample(&align_direction(a, b), a.len()) } }
fn local(s: &Shape) -> Vec<Pt> { s.s.points.iter().map(|p| Pt { x: p.x - s.c.0, y: p.y - s.c.1, p: p.p }).collect() }

/// قطعة محسوبة: ثلاث أشكال (أمام، جنب، خلف) بنفس عدد النقاط، ومكانها بالمجسم.
struct Part { base: Stroke, name: String, view: [Vec<Pt>; 5], c: [f32; 3], sy: f32, by: f32, w: f32, d: f32, host: Option<usize>, host_s: Option<usize>, n: [f32; 2], feature: bool, rank: [f32; 3], only: Only, twin: bool }
#[derive(Clone, Copy, PartialEq)]
enum Only { No, Side, Back }

fn inside(a: &Shape, b: &Shape) -> bool {
    a.h.0 < b.h.0 * 0.62 && a.h.1 < b.h.1 * 0.8 && (a.c.0 - b.c.0).abs() + a.h.0 * 0.5 < b.h.0 && (a.c.1 - b.c.1).abs() + a.h.1 * 0.5 < b.h.1
}
fn host_of(v: &[Shape], i: usize) -> Option<usize> {
    // أصغر شكل مغلق مرسوم گبله ويحويه
    (0..i).filter(|&j| v[j].s.fill.is_some() && inside(&v[i], &v[j])).min_by(|&a, &b| (v[a].h.0 * v[a].h.1).total_cmp(&(v[b].h.0 * v[b].h.1)))
}

/// يبني لفّة 360 من الرسمات. يرجّع معرّف العصا والعظمة وعدد القطع الي تطابقت.
pub fn build(doc: &mut Document, front: &[Id], side: &[Id], back: &[Id], side_left: bool) -> Result<serde_json::Value, String> {
    if front.iter().any(|x| side.contains(x)) { return Err("خلي رسمة الجنب بطبقة غير طبقة الأمام".into()); }
    let (f, axis) = gather(doc, front, None, false).map_err(|e| format!("رسمة الأمام {e}"))?;
    let (s, _) = gather(doc, side, Some(axis), side_left).map_err(|e| format!("رسمة الجنب {e}"))?;
    let b = if back.is_empty() { vec![] } else { gather(doc, back, Some(axis), true).map_err(|e| format!("رسمة الخلف {e}"))?.0 };
    let tall = axis[2];
    let mut items: Vec<Item> = (0..f.len()).map(|i| Item { f: Some(i), s: None, b: None, twin: false }).collect();
    let ps = pair(&f, &s, tall, 1.35);
    for &(i, j) in &ps { items[i].s = Some(j); }
    let matched = ps.len();
    // الإيد والعين الثانية: بالجنب تبين وحدة بس، فتاخذ شكل أختها
    for i in 0..f.len() {
        if items[i].s.is_some() { continue; }
        let m = mirrored(&f[i]);
        if let Some(j) = (0..f.len()).filter(|&j| j != i && ps.iter().any(|p| p.0 == j)).map(|j| (unlike(&m, &f[j], tall) + (m.c.0 - f[j].c.0).abs() / tall * 6.0, j)).filter(|x| x.0 < 0.8).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1) { items[i].s = items[j].s; items[i].twin = true; }
    }
    for (i, j) in pair(&f, &b, tall, 0.9) { if host_of(&f, i).is_none() || host_of(&b, j).is_some() && f[i].c.0.abs() < 1e9 && !b.is_empty() && host_of(&f, i).is_none() { items[i].b = Some(j); } }
    for j in 0..s.len() { if !items.iter().any(|x| x.s == Some(j)) { items.push(Item { f: None, s: Some(j), b: None, twin: false }); } }
    for j in 0..b.len() { if !items.iter().any(|x| x.b == Some(j)) { items.push(Item { f: None, s: None, b: Some(j), twin: false }); } }
    // نص عمق كل قطعة أمامية: من الجنب، وإلا نقدّره من العرض
    let half = |i: usize| -> (f32, f32, f32) { let w = f[i].h.0.max(1.0); match items[i].s { Some(j) => (w, s[j].h.0.max(1.0), s[j].c.0), None => (w, w * 0.75, 0.0) } };
    let flip = |v: &[Pt]| -> Vec<Pt> { v.iter().map(|p| Pt { x: -p.x, ..*p }).collect() };
    let mut parts: Vec<Part> = vec![];
    for it in &items {
        let main = it.f.map(|i| &f[i]).or(it.s.map(|j| &s[j])).or(it.b.map(|j| &b[j])).unwrap();
        let closed = main.s.closed || main.s.fill.is_some();
        // الأمام يبقى نقطة بنقطة مثل ما انرسم إذا نقاطه كافية
        let n = main.s.points.len().max(if closed { 72 } else { 24 }).min(600);
        let p0 = if main.s.points.len() == n { local(main) } else if closed { let l = local(main); match_closed(&l, &l, n).0 } else { resample(&local(main), n) };
        let sd = it.s.map(|j| local(&s[j])); let bk = it.b.map(|j| local(&b[j]));
        let (hostf, only) = if let Some(i) = it.f { (host_of(&f, i), Only::No) } else if let Some(j) = it.s { (host_of(&s, j).and_then(|h| items.iter().position(|x| x.f.is_some() && x.s == Some(h))), Only::Side) }
            else { (host_of(&b, it.b.unwrap()).and_then(|h| items.iter().position(|x| x.f.is_some() && x.b == Some(h))).or_else(|| (0..f.len()).filter(|&i| host_of(&f, i).is_none() && f[i].s.fill.is_some() && (f[i].c.1 - main.c.1).abs() < f[i].h.1).max_by(|&a, &b| (f[a].h.0 * f[a].h.1).total_cmp(&(f[b].h.0 * f[b].h.1)))), Only::Back) };
        let host = hostf.map(half); let hc = hostf.map_or(0.0, |i| f[i].c.0);
        let (mut w, mut d) = (it.f.map(|i| f[i].h.0), it.s.map(|j| s[j].h.0));
        let (x, z);
        match only {
            Only::No => {
                let i = it.f.unwrap(); x = f[i].c.0;
                z = match (it.s, host) { (Some(j), _) => s[j].c.0, (None, Some((hw, hd, hz))) => { let u = ((x - hc) / hw).clamp(-0.95, 0.95); hz + hd * (1.0 - u * u).sqrt() } _ => 0.0 };
                if d.is_none() { d = Some(w.unwrap() * if hostf.is_some() { 0.3 } else { 0.75 }); }
            }
            Only::Side => { let (hw, _, _) = host.unwrap_or((s[it.s.unwrap()].h.0, 0.0, 0.0)); z = s[it.s.unwrap()].c.0; x = hc - hw * 0.92; w = Some(d.unwrap() * 0.2); }
            Only::Back => { let j = it.b.unwrap(); let (_, hd, hz) = host.unwrap_or((1.0, 0.0, 0.0)); x = b[j].c.0; z = hz - hd * 0.95; w = Some(b[j].h.0); d = Some(b[j].h.0 * 0.25); }
        }
        let feature = only != Only::No || hostf.is_some();
        // خمس محطات: 0 أمام، +90، +180، -90، -180. كل محطة مطابقة للي گبلها حتى ما يلتوي الشكل
        let fr = if it.f.is_some() { p0.clone() } else if only == Only::Back { flip(&p0) } else { p0.clone() };
        let sr = sd.clone().unwrap_or_else(|| { let k = d.unwrap().max(0.5) / w.unwrap().max(0.5); fr.iter().map(|p| Pt { x: p.x * k, ..*p }).collect() });
        let br = bk.map(|v| flip(&v)).unwrap_or_else(|| flip(&fr));
        let v1 = if it.s.is_some() && it.f.is_some() { follow(&fr, &sr, closed) } else { resample_same(&fr, &sr) };
        let v2 = follow(&v1, &br, closed); let v3 = follow(&fr, &flip(&sr), closed); let v4 = follow(&v3, &br, closed);
        let nrm = host.map_or([0.0, 0.0], |(hw, hd, hz)| [(x - hc) / hw, (z - hz) / hd]);
        let rank_s = it.s.map_or(main.rank, |j| s[j].rank); // من ورا: الي جدام يصير جوه (الوجه تحت الشعر)، والي بنفس العمق يبقى ترتيبه
        let rank_b = it.b.filter(|_| hostf.is_none()).map_or({ let r = z / d.unwrap().max(1.0); main.rank - if r.abs() < 0.1 || it.s.is_some() && r.abs() < 0.3 && main.h.1 < tall * 0.06 { 0.0 } else { 5.0 * r } }, |j| b[j].rank);
        parts.push(Part { base: main.s.clone(), name: main.name.clone(), view: [fr, v1, v2, v3, v4], c: [x, main.c.1, z], sy: it.s.map_or(main.c.1, |j| s[j].c.1), by: it.b.map_or(main.c.1, |j| b[j].c.1),
            w: w.unwrap().max(0.5), d: d.unwrap().max(0.5), host: hostf, host_s: it.s.and_then(|j| host_of(&s, j)).and_then(|h| items.iter().position(|x| x.f.is_some() && x.s == Some(h))), n: nrm, feature, rank: [main.rank, rank_s, rank_b], only, twin: false });
    }
    // إلها أخت بالجهة الثانية (إيدين، رجلين، أذنين)
    for i in 0..items.len() { parts[i].twin = items[i].f.is_some() && items[i].s.is_some() && (0..items.len()).any(|j| j != i && items[j].s == items[i].s); }
    // نقاط القطعة وعمقها وشفافيتها عند زاوية
    let at = |p: &Part, a: f32| -> (Vec<(f32, f32)>, f32) {
        let (sn, cs) = a.sin_cos(); let u = sn * sn;
        let (from, to) = if a >= 0.0 { if a <= PI / 2.0 + 1e-4 { (0, 1) } else { (2, 1) } } else if a >= -PI / 2.0 - 1e-4 { (0, 3) } else { (4, 3) };
        let hw = (p.w * p.w * cs * cs + p.d * p.d * u).sqrt();
        let cx = axis[0] + p.c[0] * cs + p.c[2] * sn;
        let y0 = if from == 0 { p.c[1] } else { p.by }; let cy = y0 + (p.sy - y0) * u;
        let wide = |v: &[Pt]| v.iter().fold(0.0f32, |m, q| m.max(q.x.abs())).max(0.5);
        let (wa, wb) = (wide(&p.view[from]), wide(&p.view[to]));
        let mut v: Vec<(f32, f32)> = p.view[from].iter().zip(&p.view[to]).map(|(f, t)| (f.x / wa * (1.0 - u) + t.x / wb * u, f.y + (t.y - f.y) * u)).collect();
        // العرض الحقيقي للمجسم بهاي الزاوية
        let got = v.iter().fold(0.0f32, |m, q| m.max(q.0.abs())).max(0.05);
        let k = if p.feature { hw.min(p.w * cs.abs() + p.d * sn.abs()) / got } else { hw / got };
        for q in &mut v { q.0 = q.0 * k + cx; q.1 += cy; }
        let face = p.n[1] * cs - p.n[0] * sn;
        let vis = if !p.feature { 1.0 } else if p.only == Only::Back { (-cs * 5.0 - 0.9).clamp(0.0, 1.0) } else if p.only == Only::Side { (sn.abs() * 5.0 - 3.2).clamp(0.0, 1.0) }
            else if cs > 0.999 { 1.0 } else { (face * 5.0 + 1.1).clamp(0.0, 1.0) };
        (v, vis)
    };

    let rank = |k: usize, a: f32| -> f32 {
        let one = |p: &Part| { let (sn, cs) = a.sin_cos(); let e = if cs >= 0.0 { p.rank[0] } else { p.rank[2] };
            // القطعة البعيدة (الإيد الي ورا الجسم) تنزل جوه، والقريبة بترتيب رسمة الجنب
            let far = if p.c[0].abs() > p.w * 0.8 && p.twin { (-p.c[0].signum() * sn).min(0.0) } else { 0.0 };
            e * cs.abs() + p.rank[1] * sn.abs() + far * 2.0 };
        let p = &parts[k]; let on_side = a.sin().abs() > 0.6; let up = |p: &Part| if on_side { p.host_s.or(p.host) } else { p.host };
        let mut h = up(p); let mut top = p; let mut depth = 0.0;
        while p.feature { let Some(i) = h else { break }; top = &parts[i]; depth += 1.0; h = up(top); if depth > 8.0 { break; } }
        one(top) + if p.feature && depth > 0.0 { 1e-3 * (depth + p.rank[0]) } else { 0.0 }
    };
    let steps: Vec<f32> = (0..=STEPS).map(|i| i as f32 * PI / STEPS as f32).collect();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| (parts[a].only != Only::No).cmp(&(parts[b].only != Only::No)).then(parts[a].rank[0].total_cmp(&parts[b].rank[0])));
    // طبقة لكل قطعة: حتى تبدّل ترتيبها وتختفي لحالها
    let (mut lids, mut sids) = (vec![0; parts.len()], vec![0; parts.len()]);
    let top = doc.layers.iter().rposition(|l| front.contains(&l.id) || side.contains(&l.id) || back.contains(&l.id)).unwrap_or(0) + 1;
    for (o, &k) in order.iter().enumerate() {
        let p = &parts[k]; let (lid, sid) = (doc.alloc(), doc.alloc()); lids[k] = lid; sids[k] = sid;
        let (v, vis) = at(p, 0.0); let mut st = p.base.clone(); st.id = sid; st.skin = None; st.joints = None;
        st.points = v.iter().zip(&p.view[0]).map(|(q, r)| Pt { x: q.0, y: q.1, p: r.p }).collect();
        let mut l = Layer::new_draw(lid, &p.name); l.cells[0].strokes.push(st); if vis <= 0.0 { l.opacity = 1.0; }
        doc.layers.insert(top + o, l);
    }
    for l in doc.layers.iter_mut() { if front.contains(&l.id) || side.contains(&l.id) || back.contains(&l.id) { l.visible = false; } }
    let bone = doc.alloc();
    doc.bones.push(Bone { id: bone, name: "لفّة 360".into(), parent: None, x: axis[0], y: axis[1] - tall * 0.08, rot: 0.0, sx: 1.0, sy: 1.0, length: tall * 0.12, color: 0, limit: Some([-PI, PI]), locked: false, hidden: true, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
    let rest: Vec<(Vec<(f32, f32)>, f32)> = parts.iter().map(|p| at(p, 0.0)).collect();
    let ranks = |a: f32| -> Vec<f32> { let mut o: Vec<usize> = (0..parts.len()).collect(); o.sort_by(|&x, &y| rank(x, a).total_cmp(&rank(y, a)).then(x.cmp(&y))); let mut r = vec![0.0; parts.len()]; for (i, k) in o.iter().enumerate() { r[*k] = i as f32; } r };
    let mut here = vec![0.0; parts.len()]; for (o, &k) in order.iter().enumerate() { here[k] = o as f32; }
    for sign in [1.0f32, -1.0] {
        let mut sb = SmartBone { bone, name: if sign > 0.0 { "لفّة يمين".into() } else { "لفّة يسار".into() }, curve: vec![[0.0, 0.0], [sign * PI, STEPS as f32]], samples: vec![], paint: vec![], alpha: vec![], grad: vec![] };
        for (i, &a0) in steps.iter().enumerate() {
            let a = a0 * sign; let mut smp = SmartSample { t: i as f32, ..Default::default() };
            let rk = ranks(a);
            for k in 0..parts.len() {
                let (v, _) = at(&parts[k], a);
                smp.points.push((sids[k], v.iter().zip(&rest[k].0).map(|(p, q)| [p.0 - q.0, p.1 - q.1]).collect()));
                if i > 0 && (rk[k] - here[k]).abs() > 0.5 { smp.z.push((lids[k], rk[k] - here[k])); }
            }
            sb.samples.push(smp);
        }
        for k in 0..parts.len() {
            if !parts[k].feature { continue; }
            let keys: Vec<(f32, f32)> = steps.iter().enumerate().map(|(i, &a)| (i as f32, at(&parts[k], a * sign).1 - 1.0)).collect();
            if keys.iter().any(|x| x.1 < -0.01) { sb.alpha.push((lids[k], keys)); }
        }
        doc.smart_bones.push(sb);
    }
    // قطع الجنب والخلف لازم تختفي وهي بالأمام: العظمة الذكية نايمة عند الصفر، فالطبقة نفسها تبدي مخفية
    for k in 0..parts.len() { if parts[k].only != Only::No { doc.layer_mut(lids[k]).unwrap().opacity = 0.0; for sb in doc.smart_bones.iter_mut().rev().take(2) { for x in sb.alpha.iter_mut().filter(|x| x.0 == lids[k]) { for y in &mut x.1 { y.1 += 1.0; } } } } }
    let cid = doc.alloc(); let row = doc.controllers.len() as f32;
    doc.controllers.push(Controller { id: cid, name: "لفّة 360".into(), kind: "turn".into(), value: [0.0; 2], ui: [0.12, 0.15 + (row % 5.0) * 0.15, 52.0], visible: true, locked: false,
        bindings: vec![CtlBinding { target: Target::Bone(bone), channel: Channel::Rot, axis: Axis::X, scale: PI, offset: 0.0 }], actions: vec![] });
    crate::smart::compact(doc);

    Ok(serde_json::json!({"controller": cid, "bone": bone, "parts": parts.len(), "matched": matched, "front": f.len(), "guessed": items.iter().filter(|x| x.f.is_some() && x.s.is_none()).count()}))
}
fn resample_same(a: &[Pt], b: &[Pt]) -> Vec<Pt> { if a.len() == b.len() { b.to_vec() } else { resample(b, a.len()) } }

/// مفاتيح لفّة كاملة: من زاوية لزاوية (درجات)، وتعبر الـ180 بدون رجعة.
pub fn spin(doc: &mut Document, ctl: Id, frame: f32, frames: f32, from: f32, to: f32) -> Result<(), String> {
    if doc.controller(ctl).is_none() { return Err("عصا اللفّة غير موجودة".into()); }
    if (to - from).abs() < 0.5 { return Err("اختار زاويتين مختلفات".into()); }
    let ease = |u: f32| u * u * (3.0 - 2.0 * u); let deg = |u: f32| from + (to - from) * ease(u);
    let steps = (((to - from).abs() / 15.0).ceil() as usize).clamp(1, 240); let mut keys: Vec<Key> = vec![];
    let mut put = |f: f32, v: f32, step: bool| { keys.retain(|k| (k.frame - f).abs() > 1e-4); keys.push(Key { frame: f, value: v, interp: if step { Interp::Step } else { Interp::Linear } }); };
    let turn = |d: f32| (d / 360.0 + 0.5).floor();
    for i in 0..=steps {
        let u = i as f32 / steps as f32; let d = deg(u);
        // عبور الظهر: +180 و-180 نفس الوقفة، فنبدّل بيناتهم بلحظتها بدون رجعة
        if i > 0 {
            let (mut lo, mut hi) = ((i - 1) as f32 / steps as f32, u); let (ta, tb) = (turn(deg(lo) - 1e-3 * (to - from).signum()), turn(d - 1e-3 * (to - from).signum()));
            if ta != tb {
                let edge = (ta.max(tb) - 0.5) * 360.0;
                for _ in 0..24 { let m = (lo + hi) * 0.5; if (deg(m) < edge) == (to > from) { lo = m; } else { hi = m; } }
                let up = (to - from).signum(); let f = frame + frames * hi; put(f - 0.005, up, true); put(f + 0.005, -up, false);
            }
        }
        let r = d - 360.0 * turn(d); if r.abs() < 179.5 || i == 0 || i == steps { put(frame + frames * u, r / 180.0, false); }
    }
    keys.sort_by(|p, q| p.frame.total_cmp(&q.frame));
    doc.frames = doc.frames.max((frame + frames) as u32 + 1);
    let (a, b) = (frame, frame + frames); let t = Target::Controller(ctl);
    match doc.tracks.iter_mut().find(|x| x.target == t && x.channel == Channel::X) {
        Some(x) => { x.keys.retain(|k| k.frame < a || k.frame > b); x.keys.extend(keys); x.keys.sort_by(|p, q| p.frame.total_cmp(&q.frame)); }
        None => doc.tracks.push(Track { target: t, channel: Channel::X, keys }),
    }
    Ok(())
}
