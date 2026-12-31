//! واجهة JSON لميزات plus.rs وفيزياء الأجسام. كل تعديل أمر واحد ينرجع بالتراجع.
use crate::command::Command;
use crate::model::*;
use crate::plus::*;
use crate::{render, Engine};
use serde_json::{json, Value};

fn f(a: &Value, k: &str) -> Result<f32, String> { a.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).filter(|x| x.is_finite()).ok_or(format!("حقل ناقص: {k}")) }
fn u(a: &Value, k: &str) -> Result<u64, String> { a.get(k).and_then(|x| x.as_u64()).ok_or(format!("حقل ناقص: {k}")) }
fn get<T: serde::de::DeserializeOwned>(a: &Value, k: &str) -> Result<Option<T>, String> {
    match a.get(k) { None | Some(Value::Null) => Ok(None), Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| format!("{k}: {e}")) }
}
fn ids(a: &Value) -> Vec<Id> { a.get("ids").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default() }

impl LayerPlus {
    /// الشخصية تنتقل لمشهد ثاني: أرقام جديدة، ومكان وحجم جديد.
    pub fn moved(&mut self, m: &dyn Fn(Id) -> Id, pt: &dyn Fn(f32, f32) -> (f32, f32)) {
        let o = pt(0.0, 0.0); let (kx, ky) = (pt(1.0, 0.0).0 - o.0, pt(0.0, 1.0).1 - o.1);
        let all = |v: &mut Vec<[f32; 2]>| for p in v.iter_mut() { let q = pt(p[0], p[1]); *p = [q.0, q.1]; };
        if self.patch != 0 { self.patch = m(self.patch); }
        if self.under != 0 { self.under = m(self.under); }
        if let Some(c) = &mut self.curver { all(&mut c.rest); for k in &mut c.keys { all(&mut k.pts); } if let Some(d) = &mut c.dial { d.id = m(d.id); } }
        if let Some(c) = &mut self.warp { all(&mut c.rest); for k in &mut c.keys { all(&mut k.pts); } if let Some(d) = &mut c.dial { d.id = m(d.id); } }
        if let Some(t) = &mut self.turn {
            let (a, b) = (pt(t.rect[0], t.rect[1]), pt(t.rect[0] + t.rect[2], t.rect[1] + t.rect[3]));
            t.rect = [a.0.min(b.0), a.1.min(b.1), (b.0 - a.0).abs(), (b.1 - a.1).abs()];
            if kx < 0.0 { for k in &mut t.keys { k[1] = -k[1]; } if t.dial.is_some() { t.max = -t.max; } }
            t.dial = t.dial.map(m);
        }
        self.liquid *= ky;
        if let Some(s) = &mut self.solid { let q = pt(s.x, s.y); s.x = q.0; s.y = q.1; s.size *= ky; s.outline *= ky; }
    }
    pub fn retime(&mut self, k: f32) {
        for q in &mut self.depth { q[0] *= k; }
        if let Some(c) = self.curver.as_mut().filter(|c| c.dial.is_none()) { for q in &mut c.keys { q.at *= k; } }
        if let Some(c) = self.warp.as_mut().filter(|c| c.dial.is_none()) { for q in &mut c.keys { q.at *= k; } }
        if let Some(t) = &mut self.turn { for q in &mut t.keys { q[0] *= k; } }
        if let Some(t) = &mut self.solid { for q in &mut t.keys { q[0] *= k; } }
    }
}
impl StrokePlus {
    pub fn moved(&mut self, m: &dyn Fn(Id) -> Id, pt: &dyn Fn(f32, f32) -> (f32, f32)) {
        let k = (pt(0.0, 1.0).1 - pt(0.0, 0.0).1).abs();
        if self.style != 0 { self.style = m(self.style); }
        for d in &mut self.dots { let q = pt(d.x, d.y); d.x = q.0; d.y = q.1; d.r *= k; }
        if let Some(h) = &mut self.halftone { h.size *= k; }
    }
    pub fn retime(&mut self, k: f32) { for q in &mut self.reveal { q[0] *= k; } for q in &mut self.wide { q[0] *= k; } }
}

impl Engine {
    fn doc_plus(&self) -> DocPlus { self.doc.plus.as_deref().cloned().unwrap_or_default() }
    fn put_plus(&mut self, p: DocPlus) -> Result<(), String> { self.exec(Command::SetPlus { plus: Some(Box::new(p)) }).map(|_| ()) }
    /// يعدل إضافات طبقة كأمر واحد.
    fn layer_plus(&mut self, id: Id, go: impl FnOnce(&mut LayerPlus) -> Result<(), String>) -> Result<(), String> {
        let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
        let mut p = l.plus.take().unwrap_or_default(); go(&mut p)?;
        l.plus = (*p != LayerPlus::default()).then_some(p);
        self.exec(Command::ReplaceLayer { layer: l }).map(|_| ())
    }
    /// يعدل إضافات خطوط (المحددة، أو كل خطوط الطبقة إذا ماكو تحديد).
    fn stroke_plus(&mut self, a: &Value, mut go: impl FnMut(usize, usize, &mut Stroke, &mut StrokePlus)) -> Result<Value, String> {
        let layer = u(a, "layer")?; let want = ids(a);
        let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
        let at = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u32;
        let ci = Document::cell_index_at(l, at).ok_or("ماكو رسم بهالإطار")?;
        let mut v: Vec<Stroke> = l.cells[ci].strokes.iter().filter(|s| want.is_empty() || want.contains(&s.id)).cloned().collect();
        let n = v.len(); if n == 0 { return Err("الطبقة فارغة: ارسم شي أول".into()); }
        for (i, s) in v.iter_mut().enumerate() { let mut p = s.plus.take().unwrap_or_default(); go(i, n, s, &mut p); s.plus = (*p != StrokePlus::default()).then_some(p); }
        self.exec(Command::SetStrokes { layer, strokes: v })?;
        Ok(json!(n))
    }
    /// صندوق رسم الطبقة بوضع الراحة (قبل العظام).
    fn rest_box(&self, id: Id) -> Result<[f32; 4], String> {
        let l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?;
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut on = |x: f32, y: f32| b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
        for p in l.cells.iter().flat_map(|c| &c.strokes).flat_map(|s| &s.points) { on(p.x, p.y); }
        if let Some(img) = &l.image {
            let ctx = render::frame_ctx(&self.doc, -1.0);
            if let Some(r) = render::region_of(img, None) { let m = render::image_matrix(&self.doc, &ctx, l, img, r); for (x, y) in [(0.0, 0.0), (r[2], 0.0), (r[2], r[3]), (0.0, r[3])] { let q = m.apply(x, y); on(q.0, q.1); } }
        }
        if b[2] <= b[0] || b[3] <= b[1] { return Err("الطبقة فارغة: ارسم شي أول".into()); }
        Ok([b[0], b[1], b[2] - b[0], b[3] - b[1]])
    }

    /// من وضع الراحة لمكان الطبقة بهالإطار: المستخدم يلمس الي يشوفه، والمحرك يحفظ بوضع الراحة.
    fn layer_map(&self, id: Id, frame: f32) -> Result<crate::geom::Affine, String> {
        let l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?; let ctx = render::frame_ctx(&self.doc, frame);
        if let Some((img, r)) = l.image.as_ref().and_then(|i| Some((i, render::region_of(i, None)?))) {
            let rest = render::image_matrix(&self.doc, &render::frame_ctx(&self.doc, -1.0), l, img, r);
            return Ok(rest.invert().map_or(crate::geom::Affine::IDENTITY, |v| render::image_matrix(&self.doc, &ctx, l, img, r).mul(&v)));
        }
        let (mut a, mut b) = (vec![], vec![]);
        if let Some(ci) = Document::cell_index_at(l, frame.max(0.0) as u32) { for s in &l.cells[ci].strokes { a.extend(s.points.iter().copied()); b.extend(render::posed_points(&self.doc, &ctx, l, s)); } }
        Ok(if a.len() < 3 { crate::geom::Affine::IDENTITY } else { render::best_fit(&a, &b) })
    }

    pub(crate) fn plus_call(&mut self, method: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match method {
            "styles" => Ok(json!(self.doc.plus.as_ref().map(|p| p.styles.clone()).unwrap_or_default())),
            "style_set" => (|| {
                // نمط موحد: {id?, name, line?, fill?, width?}. تغييره يغير كل الخطوط الي عليه
                let mut p = self.doc_plus(); let id = a.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
                let old = p.styles.iter().position(|s| s.id == id);
                if id != 0 && old.is_none() { return Err("النمط غير موجود".into()); }
                let mut s = old.map(|i| p.styles[i].clone()).unwrap_or(Style { id: self.doc.next_id, name: format!("نمط {}", p.styles.len() + 1), line: None, fill: None, width: None });
                if let Some(n) = a.get("name").and_then(|v| v.as_str()) { s.name = n.into(); }
                if a.get("line").is_some() { s.line = get(a, "line")?; } if a.get("fill").is_some() { s.fill = get(a, "fill")?; }
                if a.get("width").is_some() { s.width = get::<f32>(a, "width")?.map(|w| w.clamp(0.0, 400.0)); }
                let id = s.id; match old { Some(i) => p.styles[i] = s, None => { self.doc.alloc(); p.styles.push(s) } }
                self.put_plus(p)?; Ok(json!(id))
            })(),
            "style_remove" => (|| {
                // الخطوط تاخذ لون النمط قبل ما ينحذف، فشكلها ما يتغير
                let id = u(a, "id")?; let mut d = self.doc.clone(); let mut p = self.doc_plus();
                let s = p.styles.iter().position(|s| s.id == id).map(|i| p.styles.remove(i)).ok_or("النمط غير موجود")?;
                for t in d.layers.iter_mut().flat_map(|l| &mut l.cells).flat_map(|c| &mut c.strokes) {
                    let Some(x) = t.plus.as_mut().filter(|x| x.style == id) else { continue }; x.style = 0;
                    if **x == StrokePlus::default() { t.plus = None; }
                    if let Some(c) = s.line { t.color = c; } if let (Some(c), true) = (s.fill, t.fill.is_some()) { t.fill = Some(c); } if let (Some(w), true) = (s.width, t.width > 0.0) { t.width = w; }
                }
                d.plus = (p != DocPlus::default()).then(|| Box::new(p)); self.commit_doc(d)?; Ok(Value::Null)
            })(),
            "style_apply" => (|| {
                let id = a.get("style").and_then(|v| v.as_u64()).unwrap_or(0);
                if id != 0 && !self.doc_plus().styles.iter().any(|s| s.id == id) { return Err("النمط غير موجود".into()); }
                self.stroke_plus(a, |_, _, _, p| p.style = id)
            })(),
            "draw_on" => (|| {
                // الخط يرسم نفسه: {layer, ids?, from, len, stagger 0..1, erase?}؛ len=0 يشيله
                let (from, len) = (f(a, "from")?.max(0.0), f(a, "len")?); let st = f(a, "stagger").unwrap_or(1.0).clamp(0.0, 1.0);
                let out = a.get("erase").and_then(|v| v.as_bool()).unwrap_or(false);
                self.stroke_plus(a, |i, n, _, p| {
                    p.reveal.clear(); if len < 1.0 { return; }
                    let each = len / (1.0 + st * (n - 1) as f32); let t = from + each * st * i as f32;
                    p.reveal = if out { vec![[t, 0.0, 1.0], [t + each, 1.0, 1.0]] } else { vec![[t, 0.0, 0.0], [t + each, 0.0, 1.0]] };
                })
            })(),
            "width_key" => (|| {
                let fr = f(a, "frame")?.max(0.0); let k: Option<f32> = get(a, "k")?;
                self.stroke_plus(a, |_, _, _, p| match k { Some(k) => { if p.wide.is_empty() && fr > 0.0 { p.wide.push([0.0, 1.0]); } put_key(&mut p.wide, [fr, k.clamp(0.0, 20.0)]) } None => p.wide.clear() })
            })(),
            "color_dot" => (|| {
                // نقطة لون بمكان اللمسة: على أعلى شكل تحتها. color فارغ = يشيل كل النقاط
                let layer = u(a, "layer")?;
                let Some(color) = get::<u32>(a, "color")? else { return self.stroke_plus(a, |_, _, _, p| p.dots.clear()) };
                let fr = f(a, "frame")?; let (x, y, r) = (f(a, "x")?, f(a, "y")?, f(a, "r")?.clamp(1.0, 4000.0));
                let ctx = render::frame_ctx(&self.doc, fr); let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                let ci = Document::cell_index_at(l, fr.max(0.0) as u32).ok_or("ماكو رسم بهالإطار")?;
                let (sid, q) = l.cells[ci].strokes.iter().rev().filter(|s| s.fill.is_some()).find_map(|s| {
                    let now = render::posed_points(&self.doc, &ctx, l, s); let poly: Vec<(f32, f32)> = now.iter().map(|p| (p.0, p.1)).collect();
                    crate::geom::point_in_polygon(x, y, &poly).then(|| Some((s.id, render::best_fit(&s.points, &now).invert()?.apply(x, y))))?
                }).ok_or("المس داخل شكل ملوّن")?;
                let mut b = a.clone(); b["ids"] = json!([sid]);
                self.stroke_plus(&b, |_, _, _, p| if p.dots.len() < 24 { p.dots.push(ColorDot { x: q.0, y: q.1, r, color }) })
            })(),
            "halftone" => (|| { let h: Option<Halftone> = get(a, "value")?; self.stroke_plus(a, |_, _, s, p| if s.fill.is_some() || h.is_none() { p.halftone = h }) })(),
            "auto_shade" => (|| {
                // تظليل تلقائي لكل التعبئات من جهة ضوء وحدة: {layer | كل الطبقات, angle, strength, soft}
                let (an, st) = (f(a, "angle").unwrap_or(-50.0).to_radians(), f(a, "strength").unwrap_or(0.35).clamp(0.0, 1.0));
                let only = a.get("layer").and_then(|v| v.as_u64()); let off = st <= 0.0; let soft = f(a, "soft").unwrap_or(0.35).clamp(0.0, 1.0);
                let mut d = self.doc.clone(); let mut n = 0;
                for s in d.layers.iter_mut().filter(|l| only.map_or(l.visible && !l.ground, |o| o == l.id)).flat_map(|l| &mut l.cells).flat_map(|c| &mut c.strokes) {
                    if s.fill.map_or(true, |c| c >> 24 < 200) || s.points.len() < 3 { continue; }
                    let Some((x0, y0, x1, y1)) = crate::stroke::bbox(&s.points) else { continue };
                    let r = (x1 - x0).min(y1 - y0); if r < 6.0 && !off { continue; }
                    let k = r * 0.16; n += 1;
                    s.shade = (!off).then(|| Shade { soft: 0.0, dx: an.cos() * k, dy: an.sin() * k, blur: k * soft, color: ((st * 200.0) as u32) << 24 | 0x1A1030 });
                }
                if n == 0 { return Err("ماكو تعبئات تتظلل".into()); }
                self.commit_doc(d)?; Ok(json!(n))
            })(),
            "patch_set" => (|| { let (l, t) = (u(a, "layer")?, a.get("target").and_then(|v| v.as_u64()).unwrap_or(0)); if t != 0 && (t == l || self.doc.layer(t).is_none()) { return Err("اختار طبقة ثانية للرقعة".into()); } self.layer_plus(l, |p| { p.patch = t; Ok(()) })?; Ok(Value::Null) })(),
            "patch_make" => (|| {
                // رقعة جاهزة على مفصل عظمة: دائرة بالمفصل، تمشي ويا العظمة وتغطي خط الحد
                let (b, t) = (u(a, "bone")?, u(a, "target")?); let bi = self.doc.bone_index(b).ok_or("العظمة غير موجودة")?; let ti = self.doc.layer_index(t).ok_or("الطبقة غير موجودة")?;
                let w = crate::rig::world(&self.doc, &crate::rig::rest_locals(&self.doc)); let (x, y) = (w[bi].tx, w[bi].ty);
                let r = f(a, "r").unwrap_or(self.doc.bones[bi].length * 0.22).clamp(3.0, 2000.0);
                let mut d = self.doc.clone(); let (lid, sid) = (d.alloc(), d.alloc());
                let mut l = Layer::new_draw(lid, &format!("رقعة {}", self.doc.bones[bi].name)); l.bone = Some(b);
                let pts = (0..28).map(|i| { let (s, c) = (i as f32 / 28.0 * std::f32::consts::TAU).sin_cos(); Pt { x: x + c * r, y: y + s * r, p: 1.0 } }).collect();
                l.cells[0].strokes.push(Stroke { id: sid, color: 0, width: 0.0, brush: Brush::Ink, opacity: 1.0, points: pts, fill: Some(0xFFFFFFFF), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
                l.plus = Some(Box::new(LayerPlus { patch: t, ..Default::default() }));
                // فوق الطبقتين حتى تغطي خط الي تحتها والي فوگها
                let over = a.get("over").and_then(|v| v.as_u64()).and_then(|o| self.doc.layer_index(o)).unwrap_or(ti).max(ti);
                d.layers.insert(over + 1, l); self.commit_doc(d)?; Ok(json!(lid))
            })(),
            "curver_add" => (|| {
                let id = u(a, "layer")?; let n = a.get("n").and_then(|v| v.as_u64()).unwrap_or(4).clamp(2, 10) as usize;
                let rest: Vec<[f32; 2]> = match get(a, "pts")? { Some(p) => p, None => {
                    let b = self.rest_box(id)?; let t = |i: usize| i as f32 / (n - 1) as f32;
                    (0..n).map(|i| if b[2] >= b[3] { [b[0] + b[2] * t(i), b[1] + b[3] / 2.0] } else { [b[0] + b[2] / 2.0, b[1] + b[3] * t(i)] }).collect()
                } };
                if rest.len() < 2 || rest.len() > 32 || rest.iter().flatten().any(|v| !v.is_finite()) { return Err("المنحني يحتاج من نقطتين لـ32".into()); }
                let dial = get(a, "dial")?;
                self.layer_plus(id, |p| { p.curver = Some(Curver { rest, keys: vec![], dial }); Ok(()) })?; Ok(Value::Null)
            })(),
            "warp_add" => (|| {
                // خطوط مرسومة حوالي الوجه والفم: كل خط يصير نقاط متساوية
                let id = u(a, "layer")?; self.rest_box(id)?; let mut loops: Vec<Vec<[f32; 2]>> = get(a, "loops")?.ok_or("ارسم خط حول الجزء")?;
                if let Ok(fr) = f(a, "frame") { if let Some(m) = self.layer_map(id, fr)?.invert() { for p in loops.iter_mut().flatten() { let q = m.apply(p[0], p[1]); *p = [q.0, q.1]; } } } let dial = get(a, "dial")?;
                let (mut rest, mut sizes) = (vec![], vec![]);
                for l in loops {
                    let v: Vec<Pt> = l.iter().filter(|p| p[0].is_finite() && p[1].is_finite()).map(|p| Pt { x: p[0], y: p[1], p: 1.0 }).collect(); if v.len() < 2 { continue; }
                    let len: f32 = v.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum();
                    let shut = (v[0].x - v[v.len() - 1].x).hypot(v[0].y - v[v.len() - 1].y) < len * 0.15;
                    let k = 12 + shut as usize; let mut q = crate::strokeops::resample(&v, k); if shut { q.pop(); }
                    sizes.push(q.len() as u32); rest.extend(q.iter().map(|p| [p.x, p.y]));
                }
                if rest.is_empty() { return Err("ارسم خط حول الجزء".into()); } if rest.len() > 160 { return Err("خطوط واجد: خليها أقل من 13 خط".into()); }
                let n = rest.len(); self.layer_plus(id, |p| { p.warp = Some(Warp { rest, loops: sizes, keys: vec![], dial }); Ok(()) })?; Ok(json!(n))
            })(),
            "shape_key" => (|| {
                // مفتاح للمنحني أو الشبكة الحرة: {layer, what: curver|warp, at, pts} ؛ بلا pts = يشيل المفتاح
                let (id, at) = (u(a, "layer")?, f(a, "at")?); let mut pts: Option<Vec<[f32; 2]>> = get(a, "pts")?;
                if let (Some(v), Ok(fr)) = (&mut pts, f(a, "frame")) { if let Some(m) = self.layer_map(id, fr)?.invert() { for p in v { let q = m.apply(p[0], p[1]); *p = [q.0, q.1]; } } }
                let curver = a.get("what").and_then(|v| v.as_str()) != Some("warp");
                self.layer_plus(id, |p| {
                    let (rest, keys, dial) = if curver { let c = p.curver.as_mut().ok_or("ماكو منحني على الطبقة")?; (&c.rest, &mut c.keys, c.dial) } else { let c = p.warp.as_mut().ok_or("ماكو شبكة على الطبقة")?; (&c.rest, &mut c.keys, c.dial) };
                    keys.retain(|k| (k.at - at).abs() > 1e-3);
                    if let Some(pts) = pts {
                        if pts.len() != rest.len() || pts.iter().flatten().any(|v| !v.is_finite()) { return Err("عدد النقاط ما يطابق".into()); }
                        if keys.is_empty() && (at > 0.0 || dial.is_some() && at != 0.0) { keys.push(ShapeKey { at: 0.0, pts: rest.clone() }); }
                        keys.push(ShapeKey { at, pts }); keys.sort_by(|a, b| a.at.total_cmp(&b.at));
                    }
                    Ok(())
                })?; Ok(Value::Null)
            })(),
            "shape_points" => (|| {
                let (id, at) = (u(a, "layer")?, f(a, "frame")?); let l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?;
                let ctx = render::frame_ctx(&self.doc, at); let p = l.plus.as_deref().cloned().unwrap_or_default();
                let m = self.layer_map(id, at)?;
                let now = |r: &[[f32; 2]], k: &[ShapeKey], d| shape_at(r, k, d, &ctx, &self.doc, at).iter().map(|p| { let q = m.apply(p[0], p[1]); [q.0, q.1] }).collect::<Vec<_>>();
                Ok(json!({"curver": p.curver.as_ref().map(|c| now(&c.rest, &c.keys, c.dial)), "warp": p.warp.as_ref().map(|c| now(&c.rest, &c.keys, c.dial)), "loops": p.warp.map(|w| w.loops)}))
            })(),
            "turn_add" => (|| {
                // تدوير مجسم لمجموعة طبقات بنفس الكرة: {layers, max?, bulge?, dial?: true يسوي عصا}
                let ls: Vec<Id> = get(a, "layers")?.unwrap_or_default(); if ls.is_empty() { return Err("اختار طبقة".into()); }
                let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for l in &ls { if let Ok(r) = self.rest_box(*l) { b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])]; } }
                if b[2] <= b[0] { return Err("الطبقات فارغة: ارسم شي أول".into()); }
                let rect = [b[0], b[1], b[2] - b[0], b[3] - b[1]]; let mut d = self.doc.clone();
                let (max, bulge) = (f(a, "max").unwrap_or(38.0).clamp(1.0, 80.0), f(a, "bulge").unwrap_or(0.75).clamp(0.0, 3.0));
                let dial = a.get("dial").and_then(|v| v.as_bool()).unwrap_or(true).then(|| { let id = d.alloc(); d.controllers.push(serde_json::from_value(json!({"id": id, "name": "لفة مجسمة", "kind": "head"})).unwrap()); id });
                let mut idx: Vec<usize> = ls.iter().filter_map(|l| d.layer_index(*l)).collect(); idx.sort();
                let n = idx.len();
                for (k, li) in idx.into_iter().enumerate() { let l = &mut d.layers[li]; let mut p = l.plus.take().unwrap_or_default(); p.turn = Some(Turn3 { rect, bulge, lift: 0.25 * k as f32 / n.max(2) as f32, keys: vec![], dial, max }); l.plus = Some(p); }
                self.commit_doc(d)?; Ok(json!(dial))
            })(),
            "turn_key" => (|| {
                let (fr, y, p) = (f(a, "frame")?.max(0.0), f(a, "yaw")?.clamp(-80.0, 80.0), f(a, "pitch").unwrap_or(0.0).clamp(-80.0, 80.0)); let ls: Vec<Id> = get(a, "layers")?.unwrap_or_default();
                let mut d = self.doc.clone(); let mut n = 0;
                for l in d.layers.iter_mut().filter(|l| ls.contains(&l.id)) { if let Some(t) = l.plus.as_mut().and_then(|x| x.turn.as_mut()) { put_key(&mut t.keys, [fr, y, p]); t.dial = None; n += 1; } }
                if n == 0 { return Err("ماكو تدوير مجسم على الطبقات".into()); } self.commit_doc(d)?; Ok(json!(n))
            })(),
            "liquid_set" => (|| { let k = f(a, "gap")?.clamp(0.0, 400.0); self.layer_plus(u(a, "layer")?, |p| { p.liquid = k; Ok(()) })?; Ok(Value::Null) })(),
            "depth_key" => (|| { let (fr, z) = (f(a, "frame")?.max(0.0), get::<f32>(a, "z")?); self.layer_plus(u(a, "layer")?, |p| { match z { Some(z) => put_key(&mut p.depth, [fr, z]), None => p.depth.clear() } Ok(()) })?; Ok(Value::Null) })(),
            "orbit" => (|| {
                // الطبقة تفتر حول طبقة ثانية وتصير وراها وقدامها لوحدها: {layer, around, rx, ry, frames, from?}
                let (id, c) = (u(a, "layer")?, u(a, "around")?); if id == c { return Err("اختار طبقة ثانية بالنص".into()); }
                let (b, o) = (self.rest_box(id)?, self.rest_box(c)?); let from = f(a, "from").unwrap_or(0.0).max(0.0); let n = f(a, "frames")?.clamp(4.0, 5000.0);
                let (rx, ry) = (f(a, "rx").unwrap_or(o[2] * 0.8), f(a, "ry").unwrap_or(o[3] * 0.22));
                let (dx, dy) = (o[0] + o[2] / 2.0 - b[0] - b[2] / 2.0, o[1] + o[3] / 2.0 - b[1] - b[3] / 2.0);
                let mut d = self.doc.clone(); d.tracks.retain(|t| !(t.target == Target::Layer(id) && matches!(t.channel, Channel::X | Channel::Y)));
                let (mut kx, mut ky, mut kz) = (vec![], vec![], vec![]);
                for i in 0..=24 { let (s, k) = (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos(); let fr = from + n * i as f32 / 24.0; let key = |v| Key { frame: fr, value: v, interp: Interp::Linear }; kx.push(key(dx + k * rx)); ky.push(key(dy + s * ry)); kz.push([fr, s]); }
                for (ch, keys) in [(Channel::X, kx), (Channel::Y, ky)] { d.tracks.push(Track { target: Target::Layer(id), channel: ch, keys }); }
                for (l, z) in [(id, kz), (c, vec![[0.0, 0.0]])] { let l = d.layer_mut(l).unwrap(); let mut p = l.plus.take().unwrap_or_default(); p.depth = z; l.plus = Some(p); }
                self.commit_doc(d)?; Ok(Value::Null)
            })(),
            "import_obj" => (|| {
                let mut s = read_obj(a.get("obj").and_then(|v| v.as_str()).ok_or("ملف OBJ ناقص")?, a.get("mtl").and_then(|v| v.as_str()).unwrap_or(""))?;
                let mut d = self.doc.clone(); s.x = d.width as f32 / 2.0; s.y = d.height as f32 / 2.0; s.size = d.width.min(d.height) as f32 * 0.55; s.keys = vec![[0.0, 25.0, -15.0]];
                let n = s.faces.len(); let id = d.alloc(); let mut l = Layer::new_draw(id, a.get("name").and_then(|v| v.as_str()).unwrap_or("مجسم")); l.plus = Some(Box::new(LayerPlus { solid: Some(s), ..Default::default() }));
                d.layers.push(l); self.commit_doc(d)?; Ok(json!({"layer": id, "faces": n}))
            })(),
            "solid_key" => (|| {
                let fr = f(a, "frame")?.max(0.0); let (y, p) = (f(a, "yaw")?, f(a, "pitch")?); let (x, yy, size, line): (Option<f32>, Option<f32>, Option<f32>, Option<f32>) = (get(a, "x")?, get(a, "y")?, get(a, "size")?, get(a, "outline")?);
                self.layer_plus(u(a, "layer")?, |l| { let s = l.solid.as_mut().ok_or("الطبقة مو مجسم")?; put_key(&mut s.keys, [fr, y, p]); if let Some(v) = x { s.x = v; } if let Some(v) = yy { s.y = v; } if let Some(v) = size { s.size = v.clamp(4.0, 20000.0); } if let Some(v) = line { s.outline = v.clamp(0.0, 40.0); } Ok(()) })?; Ok(Value::Null)
            })(),
            "bone_sets" => Ok(json!(self.doc.plus.as_ref().map(|p| p.bone_sets.clone()).unwrap_or_default())),
            "bone_set_add" => (|| {
                // {name, options:[{name, bones:[..]}]}
                let options: Vec<BoneSet> = get(a, "options")?.unwrap_or_default(); if options.len() < 2 { return Err("المجموعة تحتاج خيارين على الأقل".into()); }
                if options.iter().any(|o| o.bones.is_empty() || o.bones.iter().any(|b| self.doc.bone_index(*b).is_none())) { return Err("خيار بلا عظام".into()); }
                let mut p = self.doc_plus(); let id = self.doc.alloc(); p.bone_sets.push(BoneSets { id, name: a.get("name").and_then(|v| v.as_str()).unwrap_or("عظام بديلة").into(), options, keys: vec![] }); self.put_plus(p)?; Ok(json!(id))
            })(),
            "bone_set_key" => (|| {
                let (id, fr, k) = (u(a, "id")?, u(a, "frame")? as u32, u(a, "option")? as u32); let mut p = self.doc_plus(); let s = p.bone_sets.iter_mut().find(|s| s.id == id).ok_or("المجموعة غير موجودة")?;
                if k as usize >= s.options.len() { return Err("الخيار غير موجود".into()); }
                if s.keys.is_empty() && fr > 0 { s.keys.push([0, 0]); } s.keys.retain(|x| x[0] != fr); s.keys.push([fr, k]); s.keys.sort(); self.put_plus(p)?; Ok(Value::Null)
            })(),
            "bone_set_remove" => (|| { let id = u(a, "id")?; let mut p = self.doc_plus(); p.bone_sets.retain(|s| s.id != id); self.put_plus(p)?; Ok(Value::Null) })(),
            "off_bones" => (|| { let o = off_bones(&self.doc, f(a, "frame")?); Ok(json!(self.doc.bones.iter().zip(o).filter(|x| x.1).map(|x| x.0.id).collect::<Vec<_>>())) })(),
            "swing" => {
                // شعر وذيل وملابس تتهز بالوقت الحقيقي وأنت تسحب: {t} بالثواني، وبدون t يرجع للخط الزمني
                match f(a, "t") { Ok(t) => { let mut l = self.doc.live.take().unwrap_or_default(); l.t = t.max(0.0); self.doc.live = Some(l); } Err(_) => self.doc.live = None }
                self.revision += 1; Ok(Value::Null)
            }
            "layer_plus" => (|| {
                // شنو على الطبقة من ميزات، وقيمها بهالإطار (بدون نقاط المجسم)
                let l = self.doc.layer(u(a, "layer")?).ok_or("الطبقة غير موجودة")?; let fr = f(a, "frame")?; let p = l.plus.as_deref().cloned().unwrap_or_default();
                let at = |k: &[[f32; 3]]| at_keys(k, fr).map_or([0.0, 0.0], |k| [k[1], k[2]]);
                Ok(json!({"patch": p.patch, "curver": p.curver.as_ref().map(|c| json!({"keys": c.keys.iter().map(|k| k.at).collect::<Vec<_>>(), "dial": c.dial})), "warp": p.warp.as_ref().map(|c| json!({"keys": c.keys.iter().map(|k| k.at).collect::<Vec<_>>(), "dial": c.dial})),
                    "turn": p.turn.as_ref().map(|t| json!({"now": at(&t.keys), "dial": t.dial})), "liquid": p.liquid, "depth": at_keys(&p.depth, fr).map(|k| k[1]),
                    "solid": p.solid.as_ref().map(|s| json!({"now": at(&s.keys), "x": s.x, "y": s.y, "size": s.size, "outline": s.outline, "faces": s.faces.len()}))}))
            })(),
            "plus_clear" => (|| {
                // يشيل ميزة من طبقة: curver | warp | turn | liquid | depth | patch
                let what = a.get("what").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.layer_plus(u(a, "layer")?, |p| { match what.as_str() { "curver" => p.curver = None, "warp" => p.warp = None, "turn" => p.turn = None, "liquid" => p.liquid = 0.0, "depth" => p.depth.clear(), "patch" => p.patch = 0, _ => return Err("ميزة غير معروفة".into()) } Ok(()) })?; Ok(Value::Null)
            })(),
            "bodies_run" => self.bodies_run(a),
            _ => return None,
        })
    }

    /// فيزياء أجسام: تحسب كل إطار وتكتب مفاتيح X/Y/دوران على الطبقات.
    fn bodies_run(&mut self, a: &Value) -> Result<Value, String> {
        let s: crate::bodies::Setup = serde_json::from_value(a.clone()).map_err(|e| format!("إعداد غير صحيح: {e}"))?;
        if s.bodies.len() > 60 { return Err("أكثر من 60 جسم: قللهم حتى يبقى سريع".into()); }
        let ctx = render::frame_ctx(&self.doc, s.from as f32); let mut shapes = vec![];
        for b in &s.bodies {
            let l = self.doc.layer(b.layer).ok_or("الطبقة غير موجودة")?; let mut v: Vec<(f32, f32)> = vec![];
            if let Some(ci) = Document::cell_index_at(l, s.from) { for t in &l.cells[ci].strokes { v.extend(render::posed_points(&self.doc, &ctx, l, t).iter().map(|p| (p.0, p.1))); } }
            if v.is_empty() { let r = self.rest_box(b.layer)?; v = vec![(r[0], r[1]), (r[0] + r[2], r[1]), (r[0] + r[2], r[1] + r[3]), (r[0], r[1] + r[3])]; }
            shapes.push(v);
        }
        let out = crate::bodies::simulate(&s, &shapes, (self.doc.width as f32, self.doc.height as f32), self.doc.fps as f32)?;
        let mut d = self.doc.clone(); let mut n = 0;
        for (b, (c, mv)) in s.bodies.iter().zip(&out) {
            if b.fixed { continue; }
            d.layer_mut(b.layer).unwrap().pivot = Some([c.0, c.1]);
            d.tracks.retain(|t| !(t.target == Target::Layer(b.layer) && matches!(t.channel, Channel::X | Channel::Y | Channel::Rot | Channel::Sx)));
            for (ch, tol, get) in [(Channel::X, 0.15, (|m| m.0 .0) as fn(&((f32, f32), f32)) -> f32), (Channel::Y, 0.15, |m| m.0 .1), (Channel::Rot, 0.002, |m| m.1)] {
                // الدوران المستمر: المفاتيح قريبة من بعض فأقصر طريق دايماً صح
                let ks: Vec<(f32, f32)> = mv.iter().enumerate().map(|(i, m)| (s.from as f32 + i as f32, get(m))).collect();
                let keep = thin_keys(&ks, tol, if ch == Channel::Rot { 2.0 } else { f32::MAX });
                n += keep.len(); d.tracks.push(Track { target: Target::Layer(b.layer), channel: ch, keys: keep.into_iter().map(|(f, v)| Key { frame: f, value: v, interp: Interp::Linear }).collect() });
            }
        }
        d.frames = d.frames.max(s.to + 1); let mut p = self.doc_plus(); p.bodies = Some(s); d.plus = Some(Box::new(p));
        self.commit_doc(d)?; Ok(json!({"keys": n}))
    }
}

/// يشيل المفاتيح الي على خط مستقيم (بفرق أقل من tol)، وما يخلي قفزة أكبر من `jump`.
fn thin_keys(k: &[(f32, f32)], tol: f32, jump: f32) -> Vec<(f32, f32)> {
    let mut out = vec![k[0]]; let mut a = 0;
    for i in 1..k.len() {
        let e = (i + 1).min(k.len() - 1);
        let ok = i < e && (k[e].1 - k[a].1).abs() < jump && (a + 1..e).all(|j| (k[a].1 + (k[e].1 - k[a].1) * (k[j].0 - k[a].0) / (k[e].0 - k[a].0) - k[j].1).abs() <= tol);
        if !ok { out.push(k[i]); a = i; }
    }
    out
}
