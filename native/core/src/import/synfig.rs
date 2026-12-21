//! Synfig Studio (‎.sif / .sifz‎): المناطق والخطوط والدوائر والمستطيلات والمضلعات والنجوم متجهية،
//! والمجموعات بتحويلاتها. القيم المتحركة (waypoints) تنحسب بكل إطار وتنحفظ خلايا إطاراً بإطار.
use super::{argb, cubic, stroke, Imported};
use crate::geom::Affine;
use crate::model::*;
use roxmltree::Node;
use std::collections::HashMap;

struct Ctx<'a> { defs: HashMap<String, Node<'a, 'a>>, fps: f32, notes: Vec<String>, any_anim: bool }

fn time_of(s: &str, fps: f32) -> f32 {
    // "1s" "12f" "1s 6f" "0.5" "SOT" ...
    let mut t = 0.0;
    for part in s.split_whitespace() {
        if let Some(v) = part.strip_suffix('h') { t += v.parse::<f32>().unwrap_or(0.0) * 3600.0; }
        else if let Some(v) = part.strip_suffix('m') { t += v.parse::<f32>().unwrap_or(0.0) * 60.0; }
        else if let Some(v) = part.strip_suffix('s') { t += v.parse::<f32>().unwrap_or(0.0); }
        else if let Some(v) = part.strip_suffix('f') { t += v.parse::<f32>().unwrap_or(0.0) / fps; }
        else { t += part.parse::<f32>().unwrap_or(0.0); }
    }
    t
}

fn el<'a>(n: Node<'a, 'a>) -> impl Iterator<Item = Node<'a, 'a>> { n.children().filter(|c| c.is_element()) }

impl<'a> Ctx<'a> {
    /// يحل المرجع (use=":id") والقيم المتحركة إلى عقدة القيمة عند الزمن t، مع كسر بين إطارين.
    fn resolve(&mut self, n: Node<'a, 'a>, t: f32) -> (Node<'a, 'a>, Option<(Node<'a, 'a>, f32)>) {
        let n = if let Some(u) = n.attribute("use") { self.defs.get(u.trim_start_matches(':')).copied().unwrap_or(n) } else { n };
        let inner = if n.has_tag_name("param") { el(n).next().unwrap_or(n) } else { n };
        let inner = if let Some(u) = inner.attribute("use") { self.defs.get(u.trim_start_matches(':')).copied().unwrap_or(inner) } else { inner };
        if inner.has_tag_name("animated") {
            self.any_anim = true;
            let wps: Vec<(f32, Node)> = el(inner).filter(|w| w.has_tag_name("waypoint")).filter_map(|w| Some((time_of(w.attribute("time")?, self.fps), el(w).next()?))).collect();
            if wps.is_empty() { return (inner, None); }
            if t <= wps[0].0 { return (wps[0].1, None); }
            for i in 0..wps.len() - 1 {
                if t < wps[i + 1].0 {
                    let u = (t - wps[i].0) / (wps[i + 1].0 - wps[i].0).max(1e-6);
                    return (wps[i].1, Some((wps[i + 1].1, u)));
                }
            }
            return (wps[wps.len() - 1].1, None);
        }
        (inner, None)
    }
    fn param(&self, layer: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
        el(layer).find(|p| p.has_tag_name("param") && p.attribute("name") == Some(name))
    }
    fn real(&mut self, n: Option<Node<'a, 'a>>, t: f32, def: f32) -> f32 {
        let Some(n) = n else { return def };
        let (a, b) = self.resolve(n, t);
        let v = |n: Node| n.attribute("value").and_then(|v| v.parse::<f32>().ok()).unwrap_or(def);
        match b { Some((b, u)) => v(a) + (v(b) - v(a)) * u, None => v(a) }
    }
    fn boolean(&mut self, n: Option<Node<'a, 'a>>, t: f32, def: bool) -> bool {
        let Some(n) = n else { return def };
        let (a, _) = self.resolve(n, t);
        a.attribute("value").map(|v| v == "true").unwrap_or(def)
    }
    fn vec2(&mut self, n: Option<Node<'a, 'a>>, t: f32) -> (f32, f32) {
        let Some(n) = n else { return (0.0, 0.0) };
        let (a, b) = self.resolve(n, t);
        let v = |s: &mut Self, n: Node<'a, 'a>| -> (f32, f32) {
            if n.has_tag_name("vector") {
                let g = |k: &str| el(n).find(|c| c.has_tag_name(k)).and_then(|c| c.text()).and_then(|x| x.trim().parse().ok()).unwrap_or(0.0);
                (g("x"), g("y"))
            } else if n.has_tag_name("composite") {
                // متجه بصيغة نصف قطر + زاوية
                let r = s.real(el(n).find(|c| c.has_tag_name("radius")).and_then(|c| el(c).next()), t, 0.0);
                let th = el(n).find(|c| c.has_tag_name("theta")).and_then(|c| el(c).next()).map(|c| s.angle(c, t)).unwrap_or(0.0);
                (r * th.cos(), r * th.sin())
            } else { (0.0, 0.0) }
        };
        let va = v(self, a);
        match b { Some((b, u)) => { let vb = v(self, b); (va.0 + (vb.0 - va.0) * u, va.1 + (vb.1 - va.1) * u) } None => va }
    }
    fn angle(&mut self, n: Node<'a, 'a>, t: f32) -> f32 {
        let (a, b) = self.resolve(n, t);
        let v = |n: Node| n.attribute("value").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        (match b { Some((b, u)) => v(a) + (v(b) - v(a)) * u, None => v(a) }).to_radians()
    }
    fn color(&mut self, n: Option<Node<'a, 'a>>, t: f32) -> u32 {
        let Some(n) = n else { return 0xFF000000 };
        let (a, b) = self.resolve(n, t);
        let c = |n: Node| { let g = |k: &str| el(n).find(|c| c.has_tag_name(k)).and_then(|c| c.text()).and_then(|x| x.trim().parse::<f32>().ok()).unwrap_or(1.0); [g("r"), g("g"), g("b"), g("a")] };
        let ca = c(a);
        let col = match b { Some((b, u)) => { let cb = c(b); [0, 1, 2, 3].map(|i| ca[i] + (cb[i] - ca[i]) * u) } None => ca };
        // سينفيغ يخزن الألوان بفضاء خطي (gamma 2.2)
        argb(col[0].max(0.0).powf(1.0 / 2.2), col[1].max(0.0).powf(1.0 / 2.2), col[2].max(0.0).powf(1.0 / 2.2), col[3])
    }
    /// عنصر فرعي من composite: بالاسم، أو بمرجع خاصية (p1="id")، أو بالترتيب القديم (c1, c2...).
    fn child(&self, comp: Node<'a, 'a>, name: &str, pos: usize) -> Option<Node<'a, 'a>> {
        if let Some(id) = comp.attribute(name) { return self.defs.get(id.trim_start_matches(':')).copied(); }
        let n = el(comp).find(|c| c.has_tag_name(name)).or_else(|| el(comp).find(|c| c.has_tag_name(format!("c{pos}").as_str())))?;
        if let Some(u) = n.attribute("use") { return self.defs.get(u.trim_start_matches(':')).copied(); }
        Some(el(n).next().unwrap_or(n))
    }
    fn vecn(&mut self, n: Option<Node<'a, 'a>>, t: f32) -> (f32, f32) {
        match n { Some(n) if n.has_tag_name("vector") || n.has_tag_name("animated") || n.has_tag_name("composite") => self.vec2(Some(n), t), Some(n) => self.vec2(el(n).next().or(Some(n)), t), None => (0.0, 0.0) }
    }
    /// خط بيزيه سينفيغ → نقاط.
    fn bline(&mut self, n: Option<Node<'a, 'a>>, t: f32, m: &Affine) -> Option<(Vec<(f32, f32)>, bool)> {
        let (b, _) = self.resolve(n?, t);
        let closed = b.attribute("loop") == Some("true");
        // قائمة مقاطع (segment): كل مقطع p1,t1 → p2,t2
        if b.attribute("type") == Some("segment") {
            let mut out: Vec<(f32, f32)> = vec![];
            for e in el(b).filter(|e| e.has_tag_name("entry")) {
                let Some(comp) = el(e).next() else { continue };
                let comp = if let Some(u) = comp.attribute("use") { self.defs.get(u.trim_start_matches(':')).copied().unwrap_or(comp) } else { comp };
                let p1 = { let c = self.child(comp, "p1", 1); self.vecn(c, t) };
                let t1 = { let c = self.child(comp, "t1", 2); self.vecn(c, t) };
                let p2 = { let c = self.child(comp, "p2", 3); self.vecn(c, t) };
                let t2 = { let c = self.child(comp, "t2", 4); self.vecn(c, t) };
                let a = m.apply(p1.0, p1.1);
                if out.is_empty() { out.push(a); }
                let last = *out.last().unwrap();
                cubic(&mut out, last, m.apply(p1.0 + t1.0 / 3.0, p1.1 + t1.1 / 3.0), m.apply(p2.0 - t2.0 / 3.0, p2.1 - t2.1 / 3.0), m.apply(p2.0, p2.1));
            }
            return if out.len() >= 2 { Some((out, true)) } else { None };
        }
        let mut pts: Vec<((f32, f32), (f32, f32), (f32, f32))> = vec![];
        for e in el(b).filter(|e| e.has_tag_name("entry")) {
            let Some(comp) = el(e).next() else { continue };
            let comp = if let Some(u) = comp.attribute("use").or(e.attribute("use")) { self.defs.get(u.trim_start_matches(':')).copied().unwrap_or(comp) } else { comp };
            let (comp, _) = self.resolve(comp, t);
            // bline_point: point(c1) width(c2) origin(c3) split(c4) t1(c5) t2(c6)
            let p = { let c = self.child(comp, "point", 1); self.vecn(c, t) };
            let t1 = { let c = self.child(comp, "t1", 5); self.vecn(c, t) };
            let t2n = self.child(comp, "t2", 6);
            let split_n = self.child(comp, "split", 4).or_else(|| self.child(comp, "split_tangent", 4)).or_else(|| self.child(comp, "split_angle", 4));
            let split = self.boolean(split_n, t, false);
            let t2 = if split || el(comp).any(|c| c.has_tag_name("split_radius")) { self.vecn(t2n, t) } else { t1 };
            let t2 = if t2n.is_none() { t1 } else { t2 };
            pts.push((p, t1, t2));
        }
        if pts.len() < 2 { return None; }
        let mut out = vec![m.apply(pts[0].0 .0, pts[0].0 .1)];
        let n = pts.len();
        for i in 0..(if closed { n } else { n - 1 }) {
            let (a, _, at2) = pts[i]; let (b, bt1, _) = pts[(i + 1) % n];
            let c1 = m.apply(a.0 + at2.0 / 3.0, a.1 + at2.1 / 3.0);
            let c2 = m.apply(b.0 - bt1.0 / 3.0, b.1 - bt1.1 / 3.0);
            let last = *out.last().unwrap();
            cubic(&mut out, last, c1, c2, m.apply(b.0, b.1));
        }
        Some((out, closed))
    }
}

/// يرسم طبقات لوحة (من الأسفل للأعلى بترتيب الملف) → خطوط بإحداثيات المشهد.
fn canvas<'a>(cx: &mut Ctx<'a>, c: Node<'a, 'a>, t: f32, m: Affine, out: &mut Vec<Stroke>, alloc: &mut dyn FnMut() -> Id, px: f32) {
    for l in el(c).filter(|n| n.has_tag_name("layer")) {
        one_layer(cx, l, t, m, out, alloc, px);
    }
}

fn one_layer<'a>(cx: &mut Ctx<'a>, l: Node<'a, 'a>, t: f32, m: Affine, out: &mut Vec<Stroke>, alloc: &mut dyn FnMut() -> Id, px: f32) {
    {
        if l.attribute("active") == Some("false") || l.attribute("exclude_from_rendering") == Some("true") { return; }
        let ty = l.attribute("type").unwrap_or("");
        let amount = cx.real(cx.param(l, "amount"), t, 1.0);
        if amount <= 0.001 { return; }
        let col = cx.color(cx.param(l, "color"), t);
        let col = (((((col >> 24) as f32) * amount.min(1.0)) as u32) << 24) | (col & 0xFFFFFF);
        let invert = cx.boolean(cx.param(l, "invert"), t, false);
        match ty {
            "region" | "outline" | "advanced_outline" => {
                if invert { note(cx, "طبقة معكوسة (invert) انرسمت عادية"); }
                let origin = cx.vec2(cx.param(l, "origin"), t);
                let mm = m.mul(&Affine::translate(origin.0, origin.1));
                if let Some((pts, closed)) = cx.bline(cx.param(l, "bline"), t, &mm) {
                    let id = alloc();
                    if ty == "region" {
                        out.push(stroke(id, &pts, col, 0.0, Some(col), true, 1.0));
                    } else {
                        let w = cx.real(cx.param(l, "width"), t, 0.1) * px;
                        out.push(stroke(id, &pts, col, w.max(0.5), None, closed, 1.0));
                    }
                }
            }
            "circle" => {
                let o = cx.vec2(cx.param(l, "origin").or(cx.param(l, "center")), t);
                let r = cx.real(cx.param(l, "radius"), t, 1.0);
                let pts: Vec<(f32, f32)> = (0..48).map(|i| { let a = i as f32 / 48.0 * std::f32::consts::TAU; m.apply(o.0 + r * a.cos(), o.1 + r * a.sin()) }).collect();
                out.push(stroke(alloc(), &pts, col, 0.0, Some(col), true, 1.0));
            }
            "rectangle" => {
                let a = cx.vec2(cx.param(l, "point1"), t); let b = cx.vec2(cx.param(l, "point2"), t);
                let pts = [m.apply(a.0, a.1), m.apply(b.0, a.1), m.apply(b.0, b.1), m.apply(a.0, b.1)];
                out.push(stroke(alloc(), &pts, col, 0.0, Some(col), true, 1.0));
            }
            "polygon" => {
                let origin = cx.vec2(cx.param(l, "origin"), t);
                if let Some(p) = cx.param(l, "vector_list") {
                    let (list, _) = cx.resolve(p, t);
                    let ents: Vec<Node> = el(list).filter(|e| e.has_tag_name("entry")).collect();
                    let pts: Vec<(f32, f32)> = ents.into_iter().map(|e| { let v = cx.vec2(Some(e), t); m.apply(origin.0 + v.0, origin.1 + v.1) }).collect();
                    if pts.len() >= 3 { out.push(stroke(alloc(), &pts, col, 0.0, Some(col), true, 1.0)); }
                }
            }
            "star" => {
                let o = cx.vec2(cx.param(l, "origin"), t);
                let r1 = cx.real(cx.param(l, "radius1"), t, 1.0); let r2 = cx.real(cx.param(l, "radius2"), t, 0.4);
                let n = cx.real(cx.param(l, "points"), t, 5.0).max(2.0) as usize;
                let ang = cx.param(l, "angle").map(|a| cx.angle(a, t)).unwrap_or(std::f32::consts::FRAC_PI_2);
                let pts: Vec<(f32, f32)> = (0..n * 2).map(|i| { let a = ang + i as f32 / (n * 2) as f32 * std::f32::consts::TAU; let r = if i % 2 == 0 { r1 } else { r2 }; m.apply(o.0 + r * a.cos(), o.1 + r * a.sin()) }).collect();
                out.push(stroke(alloc(), &pts, col, 0.0, Some(col), true, 1.0));
            }
            "group" | "PasteCanvas" | "paste_canvas" | "switch" | "filter_group" => {
                let origin = cx.vec2(cx.param(l, "origin"), t);
                let mut gm = m;
                if let Some(tp) = cx.param(l, "transformation") {
                    let (comp, _) = cx.resolve(tp, t);
                    let sub = |k: &str| el(comp).find(|c| c.has_tag_name(k));
                    let off = cx.vec2(sub("offset").and_then(|n| el(n).next()), t);
                    let ang = sub("angle").and_then(|n| el(n).next()).map(|a| cx.angle(a, t)).unwrap_or(0.0);
                    let sc = { let s = sub("scale").and_then(|n| el(n).next()); if s.is_some() { cx.vec2(s, t) } else { (1.0, 1.0) } };
                    gm = m.mul(&Affine::trs(off.0, off.1, ang, sc.0, sc.1));
                } else {
                    let off = cx.vec2(cx.param(l, "offset"), t);
                    gm = m.mul(&Affine::translate(off.0, off.1));
                }
                gm = gm.mul(&Affine::translate(-origin.0, -origin.1));
                if let Some(cp) = cx.param(l, "canvas") {
                    let (inner, _) = cx.resolve(cp, t);
                    let inner = if inner.has_tag_name("canvas") { inner } else { el(inner).find(|c| c.has_tag_name("canvas")).unwrap_or(inner) };
                    let inner = if let Some(u) = cp.attribute("use") { cx.defs.get(u.trim_start_matches(':').trim_end_matches(".sif")).copied().unwrap_or(inner) } else { inner };
                    canvas(cx, inner, t, gm, out, alloc, px);
                }
            }
            "skeleton" | "skeleton_deformation" => note(cx, "عظام سينفيغ (Skeleton) ما انستوردت كعظام؛ انستورد الرسم بحركته المحسوبة"),
            "import" => note(cx, "صورة خارجية مرتبطة بملف سينفيغ ما انستوردت"),
            "text" => note(cx, "النص بسينفيغ ما انستورد"),
            "" => {}
            other => { let s = format!("طبقة سينفيغ «{other}» (مؤثر) ما مدعومة وانهملت"); note(cx, &s); }
        }
    }
}

fn note(cx: &mut Ctx, s: &str) { if !cx.notes.iter().any(|n| n == s) { cx.notes.push(s.into()); } }

pub fn import(title: &str, bytes: &[u8]) -> Result<Imported, String> {
    let text = String::from_utf8_lossy(bytes).to_string();
    let doc = roxmltree::Document::parse_with_options(&text, roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() }).map_err(|e| format!("ملف سينفيغ تالف: {e}"))?;
    let root = doc.root_element();
    if !root.has_tag_name("canvas") { return Err("ملف سينفيغ بدون canvas".into()); }
    let w: f32 = root.attribute("width").and_then(|v| v.parse().ok()).unwrap_or(480.0);
    let h: f32 = root.attribute("height").and_then(|v| v.parse().ok()).unwrap_or(270.0);
    let fps: f32 = root.attribute("fps").and_then(|v| v.parse().ok()).unwrap_or(24.0);
    let vb: Vec<f32> = root.attribute("view-box").unwrap_or("-4 2.25 4 -2.25").split_whitespace().filter_map(|v| v.parse().ok()).collect();
    let (tlx, tly, brx, bry) = (vb[0], vb[1], vb[2], vb[3]);
    let begin = time_of(root.attribute("begin-time").unwrap_or("0"), fps);
    let end = time_of(root.attribute("end-time").unwrap_or("0"), fps);
    let k = (1920.0 / w.max(h)).min(4.0);
    let (sw, sh) = ((w * k).round() as u32, (h * k).round() as u32);
    // وحدات سينفيغ → بكسل المشهد
    let m = Affine { a: sw as f32 / (brx - tlx), b: 0.0, c: 0.0, d: sh as f32 / (bry - tly), tx: -tlx * sw as f32 / (brx - tlx), ty: -tly * sh as f32 / (bry - tly) };
    let px = sw as f32 / (brx - tlx).abs();
    let mut defs = HashMap::new();
    for d in doc.descendants().filter(|n| n.has_tag_name("defs")) {
        for c in el(d) { if let Some(id) = c.attribute("id") { defs.insert(id.to_string(), c); } }
    }
    for c in doc.descendants().filter(|n| n.has_tag_name("canvas")) { if let Some(id) = c.attribute("id") { defs.insert(id.to_string(), c); } }
    let mut cx = Ctx { defs, fps, notes: vec![], any_anim: false };
    let frames = (((end - begin) * fps).round() as u32).max(1);
    let mut im = Imported::new("Synfig", root.children().find(|c| c.has_tag_name("name")).and_then(|n| n.text()).unwrap_or(title), sw, sh, fps.round() as u32, frames);
    if let Some(bg) = root.attribute("bgcolor") {
        let v: Vec<f32> = bg.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if v.len() == 4 && v[3] > 0.0 { im.doc.background = argb(v[0].powf(1.0 / 2.2), v[1].powf(1.0 / 2.2), v[2].powf(1.0 / 2.2), 1.0); }
    }
    // كل طبقة عليا = طبقة ريشة
    let tops: Vec<Node> = el(root).filter(|n| n.has_tag_name("layer")).collect();
    let mut total = 0;
    for l in &tops {
        let name = l.attribute("desc").unwrap_or(l.attribute("type").unwrap_or("طبقة")).to_string();
        let lid = im.doc.alloc();
        let mut layer = Layer::new_draw(lid, &name);
        layer.cells.clear();
        // نفحص إذا الطبقة متحركة
        cx.any_anim = false;
        let mut next = im.doc.next_id;
        let mut tmp = vec![];
        {
            let mut alloc = || { let i = next; next += 1; i };
            one_layer(&mut cx, *l, begin, m, &mut tmp, &mut alloc, px);
        }
        let animated = cx.any_anim && frames > 1;
        if animated {
            for f in 0..frames.min(600) {
                let mut strokes = vec![];
                {
                    let mut alloc = || { let i = next; next += 1; i };
                    one_layer(&mut cx, *l, begin + f as f32 / fps, m, &mut strokes, &mut alloc, px);
                }
                total += strokes.len();
                layer.cells.push(Cell { frame: f, strokes });
            }
        } else {
            total += tmp.len();
            layer.cells.push(Cell { frame: 0, strokes: tmp });
        }
        im.doc.next_id = next;
        if layer.cells.iter().any(|c| !c.strokes.is_empty()) { im.doc.layers.push(layer); }
    }
    if total == 0 { return Err("ملف سينفيغ ما بيه رسم متجهي نكدر نستورده".into()); }
    im.doc.meta.insert("anim.Synfig".into(), format!("0-{}", frames - 1));
    im.notes = cx.notes;
    im.notes.insert(0, format!("{} طبقة، {} شكل متجهي", im.doc.layers.len(), total));
    Ok(im)
}

