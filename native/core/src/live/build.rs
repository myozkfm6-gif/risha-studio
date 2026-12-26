//! من الأجزاء المفهومة لمشروع ريشة: طبقات vector، مرجع مخفي، لوحة ألوان، ومقاييس.
use super::*;
use super::ink::Line;
use super::parts::Figure;
use super::segment::{Seg, NONE};
use crate::model::*;
use crate::raster::Rgba;
use std::collections::HashMap;

/// تدرج خطي حقيقي بالمنطقة؟ يلائم مستوى لوني ويرجع (نقطة، لون) للطرفين.
fn gradient(m: &Work, s: &Seg, px: &[u32]) -> Option<([f32; 4], [f32; 3], [f32; 3])> {
    let step = (px.len() / 6000).max(1); let v: Vec<(f32, f32, [f32; 3])> = px.iter().step_by(step).filter(|i| s.ink[**i as usize] == 0.0 && s.tint[**i as usize] == NONE).map(|i| ((*i as usize % m.w) as f32, (*i as usize / m.w) as f32, m.lab[*i as usize])).collect(); if v.len() < 200 { return None; }
    let n = v.len() as f32; let (cx, cy) = (v.iter().map(|p| p.0).sum::<f32>() / n, v.iter().map(|p| p.1).sum::<f32>() / n); let mc = [0, 1, 2].map(|c| v.iter().map(|p| p.2[c]).sum::<f32>() / n);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0); let mut bx = [0.0f32; 3]; let mut by = [0.0f32; 3]; for p in &v { let (x, y) = (p.0 - cx, p.1 - cy); xx += x * x; yy += y * y; xy += x * y; for c in 0..3 { bx[c] += x * (p.2[c] - mc[c]); by[c] += y * (p.2[c] - mc[c]); } }
    let det = xx * yy - xy * xy; if det < 1.0 { return None; } let gx = [0, 1, 2].map(|c| (bx[c] * yy - by[c] * xy) / det); let gy = [0, 1, 2].map(|c| (by[c] * xx - bx[c] * xy) / det);
    // اتجاه التدرج من القناة الأقوى
    let c = (0..3).max_by(|a, b| gx[*a].hypot(gy[*a]).total_cmp(&gx[*b].hypot(gy[*b]))).unwrap(); let l = gx[c].hypot(gy[c]); if l < 1e-6 { return None; } let d = (gx[c] / l, gy[c] / l);
    let t: Vec<f32> = v.iter().map(|p| (p.0 - cx) * d.0 + (p.1 - cy) * d.1).collect(); let (a, b) = t.iter().fold((f32::MAX, f32::MIN), |q, x| (q.0.min(*x), q.1.max(*x)));
    let at = |t: f32| [0, 1, 2].map(|c| mc[c] + t * (gx[c] * d.0 + gy[c] * d.1)); let (ca, cb) = (at(a), at(b)); if de(&ca, &cb) < 5.0 { return None; }
    let (mut e0, mut e1) = (0.0, 0.0); for (p, t) in v.iter().zip(&t) { e0 += de(&p.2, &mc).powi(2); e1 += de(&p.2, &at(*t)).powi(2); } if e1 > e0 * 0.6 || (e1 / n).sqrt() > 4.5 { return None; }
    Some(([cx + d.0 * a, cy + d.1 * a, cx + d.0 * b, cy + d.1 * b], ca, cb))
}

pub struct Out { pub doc: Document, pub assets: HashMap<Id, Vec<u8>> }

pub fn make(m: &Work, s: &Seg, f: &Figure, o: &Opt, img: &Rgba, name: &str, src: &[u8], note: &mut serde_json::Value) -> Result<Out, String> {
    let (w, h) = (m.w, m.h); let big = img.w.max(img.h) as f32; let side = big.clamp(1080.0, 2160.0); let (dw, dh) = ((img.w as f32 * side / big).round().max(16.0), (img.h as f32 * side / big).round().max(16.0)); let k = dw / w as f32; let ky = dh / h as f32;
    // مركز البكسل: إحداثي العمل (x) يمثل وسط البكسل x+0.5
    let to = |x: f32, y: f32| ((x + 0.5) * k, (y + 0.5) * ky);
    let mut doc = Document::new(name, dw as u32, dh as u32, 24, 96); doc.layers.clear(); doc.background = f.bg.map_or(0xFFFFFFFF, argb); let mut assets = HashMap::new();
    // الصورة الأصلية مرجع مخفي
    let id = doc.alloc(); let mime = if src.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "" }; let bytes = if mime.is_empty() { crate::raster::encode_png(img) } else { src.to_vec() }; doc.assets.push(AssetRef { id, name: "الصورة الأصلية".into(), mime: "image/png".into(), width: img.w, height: img.h }); assets.insert(id, bytes);
    let lid = doc.alloc(); let mut l = Layer::new_draw(lid, "الصورة الأصلية (مرجع)"); l.kind = LayerKind::Image; l.cells.clear(); l.visible = false; l.locked = true; l.part = Some("reference".into());
    l.image = Some(ImagePart { asset: id, regions: vec![[0.0, 0.0, img.w as f32, img.h as f32]], region: 0, x: dw * 0.5, y: dh * 0.5, rot: 0.0, sx: dw / img.w as f32, sy: dh / img.h as f32, mesh: None }); doc.layers.push(l);
    // ترتيب الرسم لكل منطقة
    let mut order = vec![-1i32; s.regions.len()]; let mut n = 0; for p in &f.parts { for r in &p.regions { order[*r as usize] = n; n += 1; } }
    let mut px: Vec<Vec<u32>> = vec![vec![]; s.regions.len()]; for (i, r) in s.lab.iter().enumerate() { if order[*r as usize] >= 0 { px[*r as usize].push(i as u32); } }
    let ink = argb(s.ink_color); let total = f.parts.len().max(1);
    let stroke = |doc: &mut Document, color: u32, width: f32, pts: Vec<Pt>, fill: Option<u32>, closed: bool| Stroke { id: doc.alloc(), color, width, brush: Brush::Pen, opacity: 1.0, points: pts, fill, closed, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
    let poly = |p: &[P]| p.iter().map(|q| { let q = to(q.0, q.1); Pt { x: q.0, y: q.1, p: 1.0 } }).collect::<Vec<_>>();
    for (pi, p) in f.parts.iter().enumerate() {
        JOB.at(4, pi as f32 / total as f32)?; let mut st = vec![];
        for r in &p.regions { let r = *r as usize; let g = &s.regions[r]; if px[r].is_empty() { continue; }
            let mut fd = shape::Field::new(g.bb, 6 + p.extra.iter().map(|e| e.2 as i32).max().unwrap_or(0)); for i in &px[r] { fd.set((*i as usize % w) as i32, (*i as usize / w) as i32, 1.0); }
            // نوسّع جوه الي ينرسم فوگه: ما يبين خيط فاصل، والمفصل يبقى مغطى وقت الحركة
            for _ in 0..2 { let mut add = vec![]; for y in 0..fd.h as i32 { for x in 0..fd.w as i32 { let (a, b) = (x + fd.x0, y + fd.y0); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 || fd.at(a, b) > 0.0 { continue; } let q = s.lab[b as usize * w + a as usize]; if order[q as usize] > order[r] && segment::N8[..4].iter().any(|d| fd.at(a + d.0, b + d.1) > 0.0) { add.push((a, b)); } } } for (a, b) in add { fd.set(a, b, 1.0); } }
            for (rr, c, rad) in &p.extra { if *rr as usize != r { continue; } let q = rad.ceil() as i32; for dy in -q..=q { for dx in -q..=q { if (dx * dx + dy * dy) as f32 > rad * rad { continue; } let (a, b) = (c.0 as i32 + dx, c.1 as i32 + dy); if a < 0 || b < 0 || a >= w as i32 || b >= h as i32 { continue; } let t = s.lab[b as usize * w + a as usize]; if order[t as usize] > order[r] || t != NONE && order[t as usize] >= 0 && de(&s.regions[t as usize].color, &g.color) < 4.0 && s.ink[b as usize * w + a as usize] < 0.1 { fd.set(a, b, 1.0); } } } }
            let gr = gradient(m, s, &px[r]); let lab = &s.lab; let ord = &order;
            for q in shape::outline(&fd, o, &|c| { let (x, y) = (c.0.clamp(0.0, w as f32 - 1.0) as usize, c.1.clamp(0.0, h as f32 - 1.0) as usize); ord[lab[y * w + x] as usize] < ord[r] }) { let mut t = stroke(&mut doc, 0, 0.0, poly(&q), Some(argb(gr.map_or(g.color, |g| g.1))), true);
                if let Some((l, _, b)) = &gr { let (a, c) = (to(l[0], l[1]), to(l[2], l[3])); t.gradient = Some(Gradient { radial: false, color2: argb(*b), angle: 0.0, pattern: 0, size: 16.0, mid_n: 0, mid: [(0.0, 0); 6], line: Some([a.0, a.1, c.0, c.1]) }); } st.push(t); } }
        for (q, c) in &p.fills { st.push(stroke(&mut doc, 0, 0.0, poly(q), Some(argb(*c)), true)); }
        for b in &p.blobs { st.push(stroke(&mut doc, 0, 0.0, poly(&b.poly), Some(ink), true)); }
        for l in &p.lines { st.push(line(&mut doc, l, ink, &to, k)); }
        for d in &p.dots { let q = to(d.c.0, d.c.1); st.push(stroke(&mut doc, ink, d.r * 2.0 * k, vec![Pt { x: q.0, y: q.1, p: 1.0 }], None, false)); }
        for (q, c) in &p.patches { st.push(stroke(&mut doc, 0, 0.0, poly(q), Some(argb(*c)), true)); }
        if st.is_empty() { continue; }
        let lid = doc.alloc(); let mut l = Layer::new_draw(lid, &p.name); l.cells[0].strokes = st; l.part = Some(p.key.clone()); l.group = Some(p.group.clone()); l.pivot = p.pivot.map(|q| { let q = to(q.0, q.1); [q.0, q.1] }); doc.layers.push(l);
    }
    // لوحة الألوان: مجموعة ألوان المناطق، المتشابه ينضم، والأوسع أول
    let mut pal: Vec<([f32; 3], f32)> = vec![]; let mut rs: Vec<&segment::Region> = s.regions.iter().filter(|r| r.area > 30).collect(); rs.sort_by_key(|r| std::cmp::Reverse(r.area)); for r in rs { if let Some(p) = pal.iter_mut().find(|p| de(&p.0, &r.color) < 5.0) { p.1 += r.area as f32; } else { pal.push((r.color, r.area as f32)); } }
    if f.parts.iter().any(|p| !p.lines.is_empty() || !p.blobs.is_empty()) && !pal.iter().any(|p| de(&p.0, &s.ink_color) < 5.0) { pal.push((s.ink_color, 0.0)); }
    note["palette"] = serde_json::json!(pal.iter().take(24).map(|p| format!("#{:06X}", argb(p.0) & 0xFFFFFF)).collect::<Vec<_>>());
    note["joints"] = serde_json::json!(f.joints.iter().map(|j| { let q = to(j.at.0, j.at.1); serde_json::json!({"name": j.name, "x": q.0, "y": q.1, "sure": j.sure}) }).collect::<Vec<_>>());
    Ok(Out { doc, assets })
}

fn line(doc: &mut Document, l: &Line, ink: u32, to: &dyn Fn(f32, f32) -> P, k: f32) -> Stroke {
    let wide = l.pts.iter().map(|p| p[2]).fold(0.2f32, f32::max); // قلم ريشة: السمك = العرض × (0.25 + 0.75 × الضغط)
    let pts = l.pts.iter().map(|p| { let q = to(p[0], p[1]); Pt { x: q.0, y: q.1, p: ((p[2] / wide - 0.25) / 0.75).clamp(0.0, 1.0) } }).collect();
    Stroke { id: doc.alloc(), color: l.color.map_or(ink, argb), width: wide * k, brush: Brush::Pen, opacity: 1.0, points: pts, fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

/// مناطق النتيجة بيها غلط بلونها (لمعة عين صغيرة، ظل منطقة ضاعت): كل وحدة شكل بلونها الأصلي.
pub fn repair(m: &Work, s: &Seg, f: &mut Figure, r: &[[f32; 3]], o: &Opt) -> usize {
    let (w, h) = (m.w, m.h); let bad: Vec<bool> = (0..w * h).map(|i| de(&m.lab[i], &r[i]) > 9.0).collect(); let d = ink::dist(&bad, w, h); let core = 1.6 + 0.5 * m.k.max(1.0); let mut own = std::collections::HashMap::new(); for (k, p) in f.parts.iter().enumerate() { for q in &p.regions { own.insert(*q, k); } }
    // نقطّع حسب اللون حتى ما ينخلط غامگ وفاتح
    let q: Vec<u32> = (0..w * h).map(|i| if bad[i] { let c = m.lab[i]; 1 + ((c[0] / 22.0) as u32) * 64 + (((c[1] + 128.0) / 32.0) as u32) * 8 + ((c[2] + 128.0) / 32.0) as u32 } else { 0 }).collect(); let mut seen = vec![false; w * h]; let mut n = 0;
    for i0 in 0..w * h { if d[i0] < core || seen[i0] { continue; } let mut v = vec![i0]; seen[i0] = true; let mut at = 0; while at < v.len() { let i = v[at]; at += 1; let (x, y) = (i % w, i / w); for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] { if ok && bad[j] && !seen[j] && (q[j] == q[i0] || de(&m.lab[j], &m.lab[i0]) < 12.0) { seen[j] = true; v.push(j); } } }
        if v.len() < (core * core * 4.0) as usize || n >= 300 { continue; } let mut c = [0.0f32; 3]; let mut vote = std::collections::BTreeMap::new(); let k: Vec<&usize> = v.iter().filter(|i| d[**i] >= core * 0.7).collect(); for i in &k { for z in 0..3 { c[z] += m.lab[**i][z] / k.len() as f32; } } for i in &v { if let Some(p) = own.get(&s.lab[*i]) { *vote.entry(*p).or_insert(0) += 1; } }
        let Some((p, _)) = vote.into_iter().max_by_key(|x| x.1) else { continue }; let bb = v.iter().fold([f32::MAX, f32::MAX, 0.0f32, 0.0f32], |b, i| { let (x, y) = ((i % w) as f32, (i / w) as f32); [b[0].min(x), b[1].min(y), b[2].max(x + 1.0), b[3].max(y + 1.0)] }); let mut fd = shape::Field::new(bb, 2); for i in &v { fd.set((i % w) as i32, (i / w) as i32, 1.0); }
        for z in shape::outline(&fd, o, &|_| false) { f.parts[p].patches.push((z, c)); } n += 1; }
    n
}

/// يرسم النتيجة بحجم العمل.
pub fn render(doc: &Document, m: &Work) -> Vec<[f32; 3]> {
    let list = crate::render::draw_list(doc, 0.0, None); let img = crate::raster::rasterize(doc, &list, &HashMap::new(), m.w as f32 / doc.width as f32, true); compare::view(&img, m.w, m.h)
}
