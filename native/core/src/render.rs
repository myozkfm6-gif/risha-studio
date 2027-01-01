//! تجهيز قائمة الرسم لإطار: يحسب وضع العظام، يشوّه الخطوط، ويحوّل الخطوط إلى مضلعات بعرض الضغط.
//! الواجهة (Android Canvas بتسريع GPU من النظام) ترسم القائمة كما هي، فالمعاينة والتصدير متطابقان.
use crate::geom::Fcmp;
use crate::anim::{evaluate, Pose};
use crate::geom::*;
use crate::model::*;
use crate::rig;
use crate::stroke;
use std::collections::HashMap;

pub const ITEM_POLY: f32 = 0.0;
pub const ITEM_IMAGE: f32 = 1.0;
/// بداية طبقة: [2, layer_index, opacity, blend] — الواجهة تركّب الطبقة كوحدة (شفافية ودمج صحيحان).
pub const ITEM_LAYER: f32 = 2.0;
/// قناع الطبقة الحالية: [3, layer_index, invert, n_polys, (count, x, y...)×n] — يجي مباشرة بعد بداية الطبقة،
/// والطبقة تنرسم داخل اتحاد المضلعات فقط (أو خارجها إذا invert = 1).
pub const ITEM_MASK: f32 = 3.0;
/// مؤثرات الطبقة الحالية: [4, عدد، ثم لكل مؤثر 7 قيم].
pub const ITEM_FX: f32 = 4.0;
/// تدرّج للمضلع الجاي مباشرة: [5, radial, color2_hi, color2_lo, x0, y0, x1, y1] (إحداثيات الشاشة).
pub const ITEM_GRAD: f32 = 5.0;
/// صورة بشبكة تشويه: [6, layer_index, asset, alpha, blend, rx, ry, rw, rh, cols, rows, (x,y)×(cols+1)(rows+1)].
pub const ITEM_MESH: f32 = 6.0;
/// ألوان وسطية للتدرج الجاي: [7, n, (موضع، color_hi، color_lo)×n] — تجي قبل ITEM_GRAD مباشرة.
pub const ITEM_STOPS: f32 = 7.0;
/// ملمس للمضلع الجاي: [8, نوع الملمس] — التغطية تنضرب بكثافة الحبيبات (model::grain) بإحداثيات الشاشة.
pub const ITEM_TEX: f32 = 8.0;
/// تأثير التعبئة للمضلع الجاي: [9, نعومة الحافة, dx, dy, ضبابية الظل, لون×2].
pub const ITEM_SHADE: f32 = 9.0;

/// أقرب تحويل تشابه (دوران وتكبير وإزاحة) من نقاط الراحة للنقاط المتحركة: يخلي التدرج يتبع الشكل.
pub(crate) fn best_fit(rest: &[crate::model::Pt], now: &[(f32, f32, f32)]) -> Affine {
    let n = rest.len().min(now.len()).max(1) as f32;
    let (mut a, mut b) = ((0.0f32, 0.0f32), (0.0f32, 0.0f32));
    for (p, q) in rest.iter().zip(now) { a.0 += p.x / n; a.1 += p.y / n; b.0 += q.0 / n; b.1 += q.1 / n; }
    let (mut c, mut s, mut d) = (0.0f32, 0.0f32, 0.0f32);
    for (p, q) in rest.iter().zip(now) {
        let (px, py, qx, qy) = (p.x - a.0, p.y - a.1, q.0 - b.0, q.1 - b.1);
        c += px * qx + py * qy; s += px * qy - py * qx; d += px * px + py * py;
    }
    let (c, s) = if d > 1e-6 && c.hypot(s) > 1e-6 { (c / d, s / d) } else { (1.0, 0.0) };
    Affine::translate(b.0, b.1).mul(&Affine::trs(0.0, 0.0, s.atan2(c), c.hypot(s), c.hypot(s))).mul(&Affine::translate(-a.0, -a.1))
}

/// نقاط الشبكة بالإطار: مزج الأوزان، والصلابة تسحب النقطة لحركة العظمة الأقوى (تمنع الطيّ والمطّ).
pub fn posed_mesh(doc: &Document, ctx: &FrameCtx, m: &ImageMesh) -> Vec<(f32, f32)> {
    m.rest.iter().enumerate().map(|(k, p)| {
        let w = m.skin.get(k);
        let o = match w { Some(w) if !ctx.warps.is_empty() => crate::facing::shift(ctx, p[0], p[1], |on| crate::facing::held(doc, w, on)), _ => (0.0, 0.0) };
        let p = &[p[0] + o.0, p[1] + o.1];
        let (mut x, mut y, mut tw) = (0.0, 0.0, 0.0);
        let (mut best, mut bw) = (None, 0.0f32);
        if let Some(w) = w {
            for (b, wt) in w.pairs() {
                if let Some(i) = doc.bone_index(b) {
                    let (px, py) = ctx.skin[i].apply(p[0], p[1]);
                    x += px * wt; y += py * wt; tw += wt;
                    if wt > bw { bw = wt; best = Some(i); }
                }
            }
        }
        if tw <= 0.0 { return (p[0], p[1]); }
        let (sx, sy) = (x / tw, y / tw);
        let rg = m.rigid.get(k).copied().unwrap_or(0.0);
        match best {
            Some(i) if rg > 0.0 => { let (rx, ry) = ctx.skin[i].apply(p[0], p[1]); (sx + (rx - sx) * rg, sy + (ry - sy) * rg) }
            _ => (sx, sy),
        }
    }).collect()
}

fn blend_code(b: Blend) -> f32 {
    match b {
        Blend::Normal => 0.0,
        Blend::Multiply => 1.0,
        Blend::Screen => 2.0,
        Blend::Add => 3.0,
        Blend::Overlay => 4.0,
        Blend::Darken => 5.0,
        Blend::Lighten => 6.0,
        Blend::ColorDodge => 7.0,
        Blend::ColorBurn => 8.0,
        Blend::HardLight => 9.0,
        Blend::SoftLight => 10.0,
        Blend::Difference => 11.0,
        Blend::Exclusion => 12.0,
        Blend::Hue => 13.0,
        Blend::Saturation => 14.0,
        Blend::Color => 15.0,
        Blend::Luminosity => 16.0,
    }
}

fn push_color(out: &mut Vec<f32>, c: u32) {
    out.push((c >> 16) as f32);
    out.push((c & 0xFFFF) as f32);
}

pub struct FrameCtx {
    pub pose: Pose,
    pub world: Vec<Affine>,
    pub skin: Vec<Affine>,
    /// لفة الراس (شوف facing.rs)
    pub warps: Vec<crate::facing::Warp>,
    /// مراية كل عظمة (فارغة = ماكو شخصية مستديرة)
    pub turned: Vec<Affine>,
}

/// إطار سالب = وضع الراحة (لتحرير الهيكل بدون تأثير المفاتيح).
pub fn frame_ctx(doc: &Document, frame: f32) -> FrameCtx {
    let pose = if frame < 0.0 {
        let mut p = Pose::rest(doc);
        crate::control::apply_views(doc, &mut p);
        p
    } else {
        evaluate(doc, frame)
    };
    let world = rig::world(doc, &pose.locals);
    let skin = rig::skin_matrices(doc, &world);
    let mut ctx = FrameCtx { pose, world, skin, warps: vec![], turned: vec![] };
    if frame >= 0.0 { crate::facing::apply(doc, &mut ctx); }
    if frame >= 0.0 { crate::gaze::apply(doc, &mut ctx, frame); }
    ctx
}

/// الخط بألوانه الحالية إذا عظمة ذكية تغيّرها.
fn painted(ctx: &FrameCtx, s: &Stroke) -> Option<Stroke> {
    let (p, g) = (ctx.pose.stroke_paint.get(&s.id), ctx.pose.stroke_grad.get(&s.id));
    if p.is_none() && g.is_none() { return None; }
    let mut t = s.clone();
    if let Some(p) = p { t.set_paint(p); }
    if let (Some(g), Some(gr)) = (g, t.gradient.as_mut()) { gr.line = Some(*g); }
    Some(t)
}

/// الخط جاهز للرسم: ألوان العظام الذكية، النمط الموحد والسُمك المتحرك، وتشويه الطبقة بوضع الراحة (فالعظام تشيله وياها).
fn prepared(doc: &Document, ctx: &FrameCtx, s: &Stroke, frame: f32, d: Option<&crate::plus::Deform>) -> Option<Stroke> {
    let mut t = painted(ctx, s);
    if s.plus.is_some() { if let Some(n) = crate::plus::styled(doc, t.as_ref().unwrap_or(s), frame) { t = Some(n); } }
    if let Some(d) = d { for p in t.get_or_insert_with(|| s.clone()).points.iter_mut() { let q = d.apply(p.x, p.y); p.x = q.0; p.y = q.1; } }
    t
}

/// خطوط طبقة بإطار مثل ما تنرسم بالضبط (بإحداثيات المشهد، بدون كاميرا): للتصدير.
pub(crate) fn final_strokes(doc: &Document, ctx: &FrameCtx, li: usize, fi: u32) -> Vec<(Option<Stroke>, Vec<(f32, f32)>)> {
    let layer = &doc.layers[li];
    let src = cell_source(doc, layer);
    let Some(ci) = Document::cell_index_at(src, fi) else { return vec![] };
    let ho = if layer.hook_to.is_some() { doc.hook_offset(layer, fi as f32) } else { (0.0, 0.0) };
    let lm = layer_motion(layer, ctx.pose.layer_move[li]);
    let bent = crate::plus::deform(doc, ctx, layer, fi as f32);
    src.cells[ci].strokes.iter().map(|s| {
        let tint = prepared(doc, ctx, s, fi as f32, bent.as_ref());
        let mut pts = posed_points(doc, ctx, src, tint.as_ref().unwrap_or(s));
        if let Some(m) = &lm { for p in pts.iter_mut() { let (x, y) = m.apply(p.0, p.1); p.0 = x; p.1 = y; } }
        for p in pts.iter_mut() { p.0 += ho.0; p.1 += ho.1; }
        (tint, pts.iter().map(|p| (p.0, p.1)).collect())
    }).collect()
}

/// نقاط الخط بعد التشويه.
pub fn posed_points(doc: &Document, ctx: &FrameCtx, layer: &Layer, s: &Stroke) -> Vec<(f32, f32, f32)> {
    if !ctx.warps.is_empty() && !layer.ground {
        // لفة الراس: الملامح تمشي بمكان الراحة، وبعدها العظام تشيلها مثل العادة
        let whole = ctx.warps.iter().map(|w| crate::facing::layer_held(doc, layer, &w.inside)).fold(0.0, f32::max);
        let skin = s.skin.as_ref().filter(|w| w.len() == s.points.len());
        if whole > 0.0 || skin.is_some_and(|w| w.iter().any(|w| ctx.warps.iter().any(|h| crate::facing::held(doc, w, &h.inside) > 0.0))) {
            let mut t = s.clone();
            if let Some(off) = ctx.pose.stroke_off.get(&s.id) { for (p, o) in t.points.iter_mut().zip(off) { p.x += o[0]; p.y += o[1]; } }
            for (i, p) in t.points.iter_mut().enumerate() {
                let o = crate::facing::shift(ctx, p.x, p.y, |on| match skin { Some(w) => crate::facing::held(doc, &w[i], on), None => crate::facing::layer_held(doc, layer, on) });
                p.x += o.0; p.y += o.1;
            }
            return posed_points_raw(doc, ctx, layer, &t);
        }
    }
    posed_points_off(doc, ctx, layer, s)
}

fn posed_points_off(doc: &Document, ctx: &FrameCtx, layer: &Layer, s: &Stroke) -> Vec<(f32, f32, f32)> {
    // العظام الذكية تغيّر شكل النقاط (فم، جفون) قبل التشويه بالعظام
    if let Some(off) = ctx.pose.stroke_off.get(&s.id) {
        let mut t = s.clone();
        for (p, o) in t.points.iter_mut().zip(off) { p.x += o[0]; p.y += o[1]; }
        return posed_points_raw(doc, ctx, layer, &t);
    }
    posed_points_raw(doc, ctx, layer, s)
}

fn posed_points_raw(doc: &Document, ctx: &FrameCtx, layer: &Layer, s: &Stroke) -> Vec<(f32, f32, f32)> {
    let mut out = posed_points_skin(doc, ctx, layer, s);
    if layer.ground && !out.is_empty() {
        // مكانها على الأرض من عظمة «مكان الشخصية» إذا الشخصية مضافة لمشهد ثاني، والحركة يمين/يسار بس
        let top = s.skin.as_ref().and_then(|w| w.first()).map(|w| w.b0).or(layer.bone).or_else(|| layer.parents.first().map(|p| p.0)).and_then(|b| doc.bone_index(b)).map(|mut i| {
            while let Some(p) = doc.bones[i].parent.and_then(|p| doc.bone_index(p)) { i = p; }
            i
        }).filter(|&i| doc.bones[i].name.starts_with(crate::compose::CARRIER));
        let base = top.map(|i| ctx.skin[i]).unwrap_or_default();
        let turn = s.skin.as_ref().and_then(|w| w.first()).map(|w| w.b0).or(layer.bone).or_else(|| layer.parents.first().map(|p| p.0)).and_then(|b| doc.bone_index(b)).and_then(|i| ctx.turned.get(i)).copied().unwrap_or_default();
        let still = turn.invert().unwrap_or_default().mul(&base);
        let flat: Vec<(f32, f32)> = s.points.iter().map(|p| still.apply(p.x, p.y)).collect();
        // الإزاحة: معدل حركة العظام الي شايلته (القدمين مثلاً) من مواقعها، حتى دوران القدم ما يزيحه
        let ids: std::collections::BTreeSet<Id> = match &s.skin {
            Some(w) => w.iter().flat_map(|w| w.pairs().into_iter().filter(|p| p.1 > 0.0).map(|p| p.0).collect::<Vec<_>>()).collect(),
            None => layer.bone.into_iter().chain(layer.parents.iter().map(|p| p.0)).collect(),
        };
        let moves: Vec<f32> = ids.iter().filter_map(|b| doc.bone_index(*b)).filter_map(|i| {
            let o = (ctx.world[i].tx, ctx.world[i].ty);
            let r = ctx.skin[i].invert()?.apply(o.0, o.1);
            // المستديرة: الحركة قبل المراية، والظل ينعكس وياها بعدين
            let o = ctx.turned.get(i).and_then(|t| t.invert()).map_or(o, |t| t.apply(o.0, o.1));
            Some(o.0 - still.apply(r.0, r.1).0)
        }).collect();
        let dx = moves.iter().sum::<f32>() / moves.len().max(1) as f32;
        for (o, r) in out.iter_mut().zip(&flat) { let q = turn.apply(r.0 + dx, r.1); o.0 = q.0; o.1 = q.1; }
        return out;
    }
    if let Some(j) = s.joints.as_ref().filter(|j| s.skin.is_some() && j.n as usize == out.len()) { fix_joints(doc, ctx, j, &mut out); }
    out
}

/// يعيد حساب مقابض المفاصل بعد حركة العظام مثل موهو: المقبض يلف ويا منصّف الزاوية الجديدة ويطول ويا ضلعه.
/// بوضع الراحة (أو إذا الجارتين تحركن ويا نفس العظمة) التصحيح صفر.
fn fix_joints(doc: &Document, ctx: &FrameCtx, js: &Joints, out: &mut [(f32, f32, f32)]) {
    let bis = |a: [f32; 2], p: [f32; 2], b: [f32; 2]| -> Option<((f32, f32), f32, f32)> {
        let (i, o) = ((p[0] - a[0], p[1] - a[1]), (b[0] - p[0], b[1] - p[1]));
        let (li, lo) = (i.0.hypot(i.1), o.0.hypot(o.1));
        if li < 1e-3 || lo < 1e-3 { return None; }
        let t = (i.0 / li + o.0 / lo, i.1 / li + o.1 / lo);
        let l = t.0.hypot(t.1);
        // قريب من طيّة كاملة (180 درجة): المنصّف ما إله معنى ثابت
        if l < 0.05 { return None; }
        Some(((t.0 / l, t.1 / l), li, lo))
    };
    for j in &js.list {
        let (Some(b), Some(pb), Some(nb)) = (doc.bone_index(j.b), doc.bone_index(j.pb), doc.bone_index(j.nb)) else { continue };
        let m = &ctx.skin[b];
        let q = |i: usize, p: [f32; 2]| { let r = ctx.skin[i].apply(p[0], p[1]); [r.0, r.1] };
        let (Some((r0, li0, lo0)), Some((r1, li1, lo1))) = (bis(j.prev, j.p, j.next), bis(q(pb, j.prev), q(b, j.p), q(nb, j.next))) else { continue };
        let z = m.apply(0.0, 0.0);
        let lin = |v: [f32; 2]| { let r = m.apply(v[0], v[1]); (r.0 - z.0, r.1 - z.1) };
        let (ex, ey) = (lin([1.0, 0.0]), lin([0.0, 1.0]));
        if ex.0 * ey.1 - ex.1 * ey.0 <= 0.0 { continue; }
        let (c, s) = (r0.0 * r1.0 + r0.1 * r1.1, r0.0 * r1.1 - r0.1 * r1.0);
        let d = |h: [f32; 2], k: f32| { let o = lin(h); ((h[0] * c - h[1] * s) * k - o.0, (h[0] * s + h[1] * c) * k - o.1) };
        let (di, dn) = (d(j.hin, li1 / li0), d(j.hout, lo1 / lo0));
        for (i, wi, wo) in &j.at {
            if let Some(p) = out.get_mut(*i as usize) { p.0 += di.0 * wi + dn.0 * wo; p.1 += di.1 * wi + dn.1 * wo; }
        }
    }
}

fn posed_points_skin(doc: &Document, ctx: &FrameCtx, layer: &Layer, s: &Stroke) -> Vec<(f32, f32, f32)> {
    let bone_m = layer.bone.and_then(|b| doc.bone_index(b)).map(|i| ctx.skin[i]);
    let round = s.joints.as_ref().is_some_and(|j| j.round && j.n as usize == s.points.len());
    let mut arcs = vec![];
    match &s.skin {
        Some(w) if w.len() == s.points.len() => s
            .points
            .iter()
            .zip(w)
            .map(|(p, w)| {
                if round && w.w1 > 0.0 && w.d0 == [0.0; 2] && w.d1 == [0.0; 2] {
                    let k = arcs.iter().position(|a: &(Id, Id, Option<crate::joints::Arc>)| a.0 == w.b0 && a.1 == w.b1).unwrap_or_else(|| { arcs.push((w.b0, w.b1, crate::joints::Arc::new(doc, ctx, w.b0, w.b1))); arcs.len() - 1 });
                    if let Some(a) = &arcs[k].2 { let u = if a.child() == w.b1 { w.w1 } else { w.w0 } / (w.w0 + w.w1); let q = a.apply(p.x, p.y, u);
                        if w.w2 <= 0.0 { return (q.0, q.1, p.p); }
                        // عظمة ثالثة أو رابعة: الزوج يلف، والباقي ينمزج فوگه مثل العادة
                        let t0 = w.w0 + w.w1; let (mut x, mut y, mut tw) = (q.0 * t0, q.1 * t0, t0);
                        for (b, wt) in [(w.b2, w.w2), (w.b3, w.w3)] { if wt > 0.0 { if let Some(i) = doc.bone_index(b) { let r = ctx.skin[i].apply(p.x, p.y); x += r.0 * wt; y += r.1 * wt; tw += wt; } } }
                        return (x / tw, y / tw, p.p); }
                }
                let (mut x, mut y, mut tw) = (0.0, 0.0, 0.0);
                for (b, wt) in w.pairs() {
                    if let Some(i) = doc.bone_index(b) {
                        let o = w.off(b);
                        let (px, py) = ctx.skin[i].apply(p.x + o[0], p.y + o[1]);
                        x += px * wt;
                        y += py * wt;
                        tw += wt;
                    }
                }
                if tw <= 0.0 {
                    (p.x, p.y, p.p)
                } else {
                    (x / tw, y / tw, p.p)
                }
            })
            .collect(),
        _ if !layer.parents.is_empty() => {
            // أكثر من أب بأوزان: خليط حركة العظام حسب أوزانها
            let ms: Vec<(Affine, f32)> = layer.parents.iter().filter_map(|(b, w)| doc.bone_index(*b).map(|i| (ctx.skin[i], w.max(0.0)))).collect();
            let tw: f32 = ms.iter().map(|m| m.1).sum();
            s.points.iter().map(|p| {
                if tw <= 0.0 { return (p.x, p.y, p.p); }
                let (mut x, mut y) = (0.0, 0.0);
                for (m, w) in &ms { let (px, py) = m.apply(p.x, p.y); x += px * w; y += py * w; }
                (x / tw, y / tw, p.p)
            }).collect()
        }
        _ => {
            let m = bone_m.unwrap_or_default();
            s.points.iter().map(|p| { let (x, y) = m.apply(p.x, p.y); (x, y, p.p) }).collect()
        }
    }
}

/// مصفوفة رسم جزء صورة: من مستطيل المصدر (0,0,w,h) إلى المشهد.
pub fn image_matrix(doc: &Document, ctx: &FrameCtx, layer: &Layer, img: &ImagePart, region: [f32; 4]) -> Affine {
    let base = layer.bone.and_then(|b| doc.bone_index(b)).map(|i| ctx.world[i]).unwrap_or_default();
    // صورة ملامح على الراس: تمشي كلها ويا اللفة
    let o = if ctx.warps.is_empty() { None } else { layer.bone.and_then(|b| doc.bone_index(b)).and_then(|i| {
        let rest = ctx.skin[i].invert()?.mul(&ctx.world[i]);
        let c = rest.apply(img.x, img.y);
        let s = crate::facing::shift(ctx, c.0, c.1, |on| crate::facing::layer_held(doc, layer, on));
        let q = rest.invert()?.apply(c.0 + s.0, c.1 + s.1); Some((q.0 - img.x, q.1 - img.y))
    }) }.unwrap_or((0.0, 0.0));
    base.mul(&Affine::trs(img.x + o.0, img.y + o.1, img.rot, img.sx, img.sy)).mul(&Affine::translate(-region[2] * 0.5, -region[3] * 0.5))
}

pub fn region_of(img: &ImagePart, idx: Option<u32>) -> Option<[f32; 4]> {
    let i = idx.unwrap_or(img.region) as usize;
    img.regions.get(i).or_else(|| img.regions.first()).copied()
}

/// ترتيب رسم الطبقات: الترتيب الأصلي + إزاحة z المتحركة (ترتيب ثابت عند التساوي).
pub fn draw_order(pose: &Pose) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..pose.layer_z.len()).collect();
    idx.sort_by(|a, b| {
        let za = *a as f32 + pose.layer_z[*a];
        let zb = *b as f32 + pose.layer_z[*b];
        za.fcmp(&zb).then(a.cmp(b))
    });
    idx
}

#[derive(Clone, Copy, PartialEq)]
enum Parts { Fills, Lines, Both }

/// أشكال الطبقة لما تكون قناع: حسب إعدادها بدون خطوطها، أو موسعة شوية.
fn mask_shapes(doc: &Document, ctx: &FrameCtx, li: usize, fi: u32, view: Option<Affine>) -> Vec<Vec<(f32, f32)>> {
    let layer = &doc.layers[li];
    let mut polys = if layer.mask_no_lines { shapes(doc, ctx, li, fi, view, Parts::Fills) } else { vec![] };
    // طبقة خطوط بس (بدون تعبئة): قناعها خطوطها، وإلا يختفي كل المقنّع
    if polys.is_empty() { polys = shapes(doc, ctx, li, fi, view, Parts::Both); }
    if layer.mask_grow > 0.01 {
        let rings: Vec<_> = polys.iter().filter(|p| p.len() >= 3).map(|p| {
            let mut r: Vec<(f32, f32, f32)> = p.iter().map(|q| (q.0, q.1, 1.0)).collect();
            r.push(r[0]);
            stroke::outline_caps(Brush::Ink, layer.mask_grow * 2.0, &r, &[], false)
        }).collect();
        polys.extend(rings);
    }
    polys
}

/// مضلعات طبقة (تعبئات + حدود الخطوط) بإحداثيات المشهد، تُستعمل شكلاً للقناع.
pub fn layer_shapes(doc: &Document, ctx: &FrameCtx, li: usize, fi: u32, view: Option<Affine>) -> Vec<Vec<(f32, f32)>> {
    shapes(doc, ctx, li, fi, view, Parts::Both)
}

fn shapes(doc: &Document, ctx: &FrameCtx, li: usize, fi: u32, view: Option<Affine>, parts: Parts) -> Vec<Vec<(f32, f32)>> {
    let layer = &doc.layers[li];
    let mut out = vec![];
    if ctx.pose.layer_opacity[li] <= 0.0 {
        return out;
    }
    let tr = |x: f32, y: f32| view.map_or((x, y), |v| v.apply(x, y));
    match layer.kind {
        LayerKind::Draw => {
            let src = cell_source(doc, layer);
            let Some(ci) = Document::cell_index_at(src, fi) else { return out };
            let ho = if layer.hook_to.is_some() { doc.hook_offset(layer, fi as f32) } else { (0.0, 0.0) };
            let lm = layer_motion(layer, ctx.pose.layer_move[li]);
            let bent = crate::plus::deform(doc, ctx, layer, fi as f32);
            for s in &src.cells[ci].strokes {
                let tint = prepared(doc, ctx, s, fi as f32, bent.as_ref()); let s = tint.as_ref().unwrap_or(s);
                let mut pts = posed_points(doc, ctx, src, s);
                if let Some(m) = &lm { for p in pts.iter_mut() { let (x, y) = m.apply(p.0, p.1); p.0 = x; p.1 = y; } }
                for p in pts.iter_mut() { p.0 += ho.0; p.1 += ho.1; }
                if parts != Parts::Lines && s.fill.is_some() && pts.len() >= 3 {
                    out.push(pts.iter().map(|p| tr(p.0, p.1)).collect());
                }
                if parts != Parts::Fills && s.width > 0.05 && ((s.color >> 24) & 0xFF) > 0 {
                    let mut pts = pts;
                    if s.closed && pts.len() > 2 {
                        pts.push(pts[0]);
                    }
                    out.push(stroke::outline_caps(s.brush, s.width, &pts, &[], s.flat_caps && !s.closed).into_iter().map(|(x, y)| tr(x, y)).collect());
                }
            }
        }
        LayerKind::Image => {
            if let Some(img) = &layer.image {
                if let Some(r) = region_of(img, ctx.pose.layer_region[li]) {
                    let m = image_matrix(doc, ctx, layer, img, r);
                    out.push([(0.0, 0.0), (r[2], 0.0), (r[2], r[3]), (0.0, r[3])].iter().map(|&(x, y)| { let (x, y) = m.apply(x, y); tr(x, y) }).collect());
                }
            }
        }
    }
    out
}

/// خيال مجموعة كاملة بطبقة وحدة: الأشكال معتمة، والشفافية على الطبقة، فما يغمق اللون وين ما تتراكب القطع.
fn group_back(doc: &Document, ctx: &FrameCtx, b: &GroupBack, li: usize, fi: u32, cam: [f32; 4], cam_z: f32) -> (Vec<f32>, u32) {
    let alpha = ((b.color >> 24) & 0xFF) as f32 / 255.0;
    if alpha <= 0.0 { return (vec![], 0); }
    let mut out = vec![ITEM_LAYER, li as f32, alpha, 0.0];
    let mut count = 1;
    if b.blur > 0.05 {
        out.extend_from_slice(&[ITEM_FX, 1.0]);
        out.extend_from_slice(&LayerFx::Blur { radius: b.blur }.encode_at(0.0));
        count += 1;
    }
    let head = count;
    for (gi, l) in doc.layers.iter().enumerate() {
        // المقنّع بطبقة من نفس المجموعة داخل خيالها أصلاً، ورسمه بدون قناعه يطلعه برا
        if !l.visible || !b.layers.contains(&l.id) || (!l.clip_invert && l.clip.map_or(false, |c| b.layers.contains(&c))) { continue; }
        let mv = Affine::translate(b.dx, b.dy);
        let view = crate::fx::view_matrix_3d(doc, cam, cam_z, crate::fx::depth_of(doc, l.id), l.z3d).map_or(mv, |v| v.mul(&mv));
        let mut put = |pts: Vec<(f32, f32)>| {
            if pts.len() < 3 { return; }
            out.extend_from_slice(&[ITEM_POLY, li as f32, 0.0]);
            push_color(&mut out, b.color | 0xFF00_0000);
            out.extend_from_slice(&[1.0, 0.0, pts.len() as f32]);
            for (x, y) in pts { out.push(x); out.push(y); }
            count += 1;
        };
        for poly in layer_shapes(doc, ctx, gi, fi, Some(view)) {
            if b.grow > 0.01 && poly.len() >= 3 {
                let mut ring: Vec<(f32, f32, f32)> = poly.iter().map(|p| (p.0, p.1, 1.0)).collect();
                ring.push(ring[0]);
                put(stroke::outline_caps(Brush::Ink, b.grow * 2.0, &ring, &[], false));
            }
            // تحديد بلا إزاحة: داخل الشكل تغطيه المجموعة نفسها، فالحلقة تكفي
            if b.dx != 0.0 || b.dy != 0.0 || b.blur > 0.05 { put(poly); }
        }
    }
    if count == head { (vec![], 0) } else { (out, count) }
}

/// قائمة الرسم المضغوطة. `only_layer`: لرسم طبقة واحدة (مثلاً للمعاينة).
/// حركة الطبقة كلها (مسار الحركة): إزاحة ودوران حول نقطة الطبقة.
pub(crate) fn layer_motion(layer: &Layer, mv: [f32; 4]) -> Option<Affine> {
    if mv == [0.0, 0.0, 0.0, 1.0] { return None; }
    let [px, py] = layer.pivot.unwrap_or([0.0, 0.0]);
    let sc = if mv[3].is_finite() && mv[3].abs() > 1e-4 { mv[3] } else { 1.0 };
    Some(Affine::translate(px + mv[0], py + mv[1]).mul(&Affine::rotate(mv[2])).mul(&Affine::scale(sc, sc)).mul(&Affine::translate(-px, -py)))
}

/// مصدر رسمات الطبقة: نفسها، أو الطبقة الأصل إذا هي نسخة رمز.
pub fn cell_source<'a>(doc: &'a Document, layer: &'a Layer) -> &'a Layer {
    layer.symbol_of.and_then(|id| doc.layer(id)).filter(|l| l.symbol_of.is_none()).unwrap_or(layer)
}

/// حركة طبقة بإطار (من مسار الحركة)، حتى الأدوات تحوّل النقاط لمكانها الظاهر.
pub fn layer_motion_at(doc: &Document, frame: f32, layer_id: Id) -> Option<Affine> {
    let li = doc.layer_index(layer_id)?;
    let ctx = frame_ctx(doc, frame);
    layer_motion(&doc.layers[li], ctx.pose.layer_move[li])
}

/// يكتب قناع بقائمة الرسم. كل المضلعات بنفس اتجاه الدوران حتى تنجمع (مو تلغي بعضها) بقاعدة الالتفاف.
fn push_mask(out: &mut Vec<f32>, li: usize, inv: bool, polys: Vec<Vec<(f32, f32)>>) {
    out.extend_from_slice(&[ITEM_MASK, li as f32, if inv { 1.0 } else { 0.0 }, polys.len() as f32]);
    for p in polys {
        let n = p.len();
        let area: f32 = (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum();
        out.push(n as f32);
        if area < 0.0 { for (x, y) in p.iter().rev() { out.push(*x); out.push(*y); } } else { for (x, y) in &p { out.push(*x); out.push(*y); } }
    }
}

pub fn draw_list(doc: &Document, frame: f32, only_layer: Option<Id>) -> Vec<f32> { draw_some(doc, frame, only_layer, None) }

/// قائمة رسم الشخصية بس (النقل الحي): بلا باقي الطبقات وبلا كاميرا المشهد. المشروع نفسه ما ينلمس وما ينّسخ.
pub fn draw_cast(doc: &Document, frame: f32, cast: &std::collections::HashSet<Id>) -> Vec<f32> { draw_some(doc, frame, None, Some(cast)) }

/// حدود الي مبيّن من قائمة رسم. الشكل المقنّع ينحسب منه الجزء الي جوه قناعه بس.
pub fn list_bounds(v: &[f32]) -> Option<[f32; 4]> {
    const NONE: [f32; 4] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let pts = |at: usize, n: usize| v.get(at..at + n * 2).unwrap_or(&[]).chunks_exact(2).filter(|p| p[0].is_finite() && p[1].is_finite())
        .fold(NONE, |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]);
    let meet = |a: [f32; 4], b: [f32; 4]| [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    let mut all = NONE;
    let mut clip: Option<[f32; 4]> = None;
    let mut i = 1;
    while i < v.len() {
        let at = |k: usize| v.get(i + k).copied().unwrap_or(0.0);
        let mut seen = NONE;
        let kind = v[i];
        i += if kind == ITEM_LAYER { clip = None; 4 }
        else if kind == ITEM_POLY { let n = at(7) as usize; if at(5) > 0.0 { seen = pts(i + 8, n); } 8 + n * 2 }
        else if kind == ITEM_IMAGE {
            let (w, h) = (at(7), at(8));
            let m = Affine::from_array([at(9), at(10), at(11), at(12), at(13), at(14)]);
            for (x, y) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] { let (x, y) = m.apply(x, y); seen = [seen[0].min(x), seen[1].min(y), seen[2].max(x), seen[3].max(y)]; }
            15
        }
        else if kind == ITEM_MASK {
            let (inv, n) = (at(2) > 0.5, at(3) as usize);
            let mut j = i + 4; let mut b = NONE;
            for _ in 0..n { let k = v.get(j).copied().unwrap_or(0.0) as usize; let q = pts(j + 1, k); b = [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[2]), b[3].max(q[3])]; j += 1 + k * 2; }
            if !inv { clip = Some(clip.map_or(b, |c| meet(c, b))); }
            j - i
        }
        else if kind == ITEM_FX { 2 + at(1) as usize * 7 }
        else if kind == ITEM_GRAD { 8 }
        else if kind == ITEM_MESH { let n = (at(9) as usize + 1) * (at(10) as usize + 1); seen = pts(i + 11, n); 11 + n * 2 }
        else if kind == ITEM_STOPS { 2 + at(1) as usize * 3 }
        else if kind == ITEM_TEX { 2 }
        else if kind == ITEM_SHADE { 7 }
        else { break };
        if let Some(c) = clip { seen = meet(seen, c); }
        if seen[2] >= seen[0] && seen[3] >= seen[1] { all = [all[0].min(seen[0]), all[1].min(seen[1]), all[2].max(seen[2]), all[3].max(seen[3])]; }
    }
    (all[2] >= all[0]).then_some(all)
}

/// كلشي تحتاجه خطوط طبقة حتى تنرسم بمكانها.
struct Emit<'a> { more: &'a crate::more::Draw, li: usize, layer: &'a Layer, frame: f32, fi: u32, view: Option<Affine>, lmove: Option<Affine>, hook_off: (f32, f32), blend: f32 }
impl Emit<'_> {
    fn put(&self, x: f32, y: f32) -> (f32, f32) {
        let (x, y) = self.lmove.map_or((x, y), |m| m.apply(x, y));
        let (x, y) = (x + self.hook_off.0, y + self.hook_off.1);
        self.view.map_or((x, y), |v| v.apply(x, y))
    }
}

fn push_poly(out: &mut Vec<f32>, li: usize, id: Id, color: u32, alpha: f32, blend: f32, pts: &[(f32, f32)]) {
    out.extend_from_slice(&[ITEM_POLY, li as f32, id as f32]);
    push_color(out, color);
    out.extend_from_slice(&[alpha, blend, pts.len() as f32]);
    for p in pts { out.push(p.0); out.push(p.1); }
}

/// أشكال الطبقة ملتحمة مثل السائل، بلون وخط أول شكل من كل لون.
fn emit_liquid(doc: &Document, ctx: &FrameCtx, how: &Emit, strokes: &[Stroke], src: &Layer, gap: f32, out: &mut Vec<f32>, count: &mut u32) {
    let bent = crate::plus::deform(doc, ctx, how.layer, how.frame);
    let mut sets: Vec<(Stroke, Vec<Vec<(f32, f32)>>)> = vec![];
    for s in strokes {
        let tint = prepared(doc, ctx, s, how.frame.max(0.0), bent.as_ref()); let s = tint.as_ref().unwrap_or(s);
        if s.fill.is_none() || s.points.len() < 3 { continue; }
        let p: Vec<(f32, f32)> = posed_points(doc, ctx, src, s).iter().map(|p| how.put(p.0, p.1)).collect();
        match sets.iter_mut().find(|x| x.0.fill == s.fill) { Some(x) => x.1.push(p), None => sets.push((s.clone(), vec![p])) }
    }
    let zoom = how.view.map_or(1.0, |v| { let (o, k) = (v.apply(0.0, 0.0), v.apply(1.0, 0.0)); (k.0 - o.0).hypot(k.1 - o.1) });
    for (s, polys) in sets {
        for p in crate::plus::melt(&polys, gap * zoom) {
            push_poly(out, how.li, s.id, s.fill.unwrap_or(0), s.opacity, how.blend, &p); *count += 1;
            if s.width > 0.05 && s.color >> 24 > 0 {
                let mut r: Vec<(f32, f32, f32)> = p.iter().map(|q| (q.0, q.1, 1.0)).collect(); r.push(r[0]);
                push_poly(out, how.li, s.id, s.color, s.opacity, how.blend, &stroke::outline_caps(s.brush, s.width * zoom, &r, &[], false)); *count += 1;
            }
        }
    }
}

/// أقفاص المشوهات الأب (تسلسل المشوهات) بالإطار.
fn parent_cages<'a>(doc: &'a Document, layer: &Layer, frame: f32) -> Vec<(&'a crate::model::Lattice, Vec<[f32; 2]>)> {
    let mut out = vec![];
    let mut at = layer.plus.as_ref().map_or(0, |p| p.under);
    while at != 0 && out.len() < 8 {
        let Some(l) = doc.layer(at) else { break };
        if let Some(lt) = &l.lattice { out.push((lt, lt.offsets_at(frame))); }
        at = l.plus.as_ref().map_or(0, |p| p.under);
    }
    out
}

/// هل العظام واقفة بين الإطار الي قبل وهذا؟
fn resting(doc: &Document, ctx: &FrameCtx, frame: f32) -> bool {
    let other = crate::anim::evaluate_keys(doc, if frame >= 1.0 { frame - 1.0 } else { frame + 1.0 });
    let now = crate::anim::evaluate_keys(doc, frame);
    let _ = ctx;
    now.locals.iter().zip(&other.locals).all(|(a, b)| (a.x - b.x).abs() < 0.05 && (a.y - b.y).abs() < 0.05 && (a.rot - b.rot).abs() < 0.001 && (a.sx - b.sx).abs() < 0.001 && (a.sy - b.sy).abs() < 0.001)
        && now.layer_move == other.layer_move
}

/// طبقة بيها خطوط هواي تنقسم على الأنوية، والنتائج تلتحم بنفس الترتيب.
fn emit_strokes(doc: &Document, ctx: &FrameCtx, how: &Emit, strokes: &[Stroke], src: &Layer, parts: Parts, out: &mut Vec<f32>, count: &mut u32) {
    let weight: usize = strokes.iter().map(|s| s.points.len() + 20).sum();
    let hands = if weight > 6000 && !serial() { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) } else { 1 };
    if hands < 2 { return emit_some(doc, ctx, how, strokes, src, parts, out, count); }
    // أقسام متساوية بالوزن مو بالعدد
    let (mut cuts, mut sum) = (vec![0], 0);
    for (i, s) in strokes.iter().enumerate() { sum += s.points.len() + 20; if sum * hands >= weight * cuts.len() && cuts.len() < hands { cuts.push(i + 1); } }
    cuts.push(strokes.len());
    let run = |k: usize| { let (mut o, mut c) = (Vec::with_capacity(weight * 4 / hands), 0); emit_some(doc, ctx, how, &strokes[cuts[k]..cuts[k + 1]], src, parts, &mut o, &mut c); (o, c) };
    let run = &run;
    let done: Vec<(Vec<f32>, u32)> = std::thread::scope(|sc| {
        let others: Vec<_> = (1..cuts.len() - 1).map(|k| sc.spawn(move || run(k))).collect();
        std::iter::once(run(0)).chain(others.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))).collect()
    });
    for (o, c) in done { out.extend_from_slice(&o); *count += c; }
}

fn emit_some(doc: &Document, ctx: &FrameCtx, how: &Emit, strokes: &[Stroke], src: &Layer, parts: Parts, out: &mut Vec<f32>, count: &mut u32) {
    let Emit { more, li, layer, frame, fi, view, lmove, hook_off, blend } = how; let frame = *frame;
    let bent = crate::plus::deform(doc, ctx, layer, frame);
    let cages = parent_cages(doc, layer, frame);
    // رجفة «بس وقت الحركة»: إذا الشخصية واقفة ينشال التأثير
    let still = layer.line_mods.iter().any(|m| matches!(m, crate::model::LineMod::Boil { moving: true, .. })) && resting(doc, ctx, frame);
    let calm: Vec<crate::model::LineMod>;
    let mods: &[crate::model::LineMod] = if still { calm = layer.line_mods.iter().filter(|m| !matches!(m, crate::model::LineMod::Boil { moving: true, .. })).cloned().collect(); &calm } else { &layer.line_mods };
    for s in strokes {
        let tint = prepared(doc, ctx, s, frame.max(0.0), bent.as_ref()); let s = tint.as_ref().unwrap_or(s);
        let mut pts = posed_points(doc, ctx, src, s);
        if let Some(lt) = &layer.lattice {
            let offs = lt.offsets_at(frame.max(0.0));
            for p in pts.iter_mut() { let (x, y) = lt.deform(&offs, p.0, p.1); p.0 = x; p.1 = y; }
        }
        for (lt, offs) in &cages { for p in pts.iter_mut() { let (x, y) = lt.deform(offs, p.0, p.1); p.0 = x; p.1 = y; } }
        if let Some(m) = lmove { for p in pts.iter_mut() { let (x, y) = m.apply(p.0, p.1); p.0 = x; p.1 = y; } }
        if *hook_off != (0.0, 0.0) { for p in pts.iter_mut() { p.0 += hook_off.0; p.1 += hook_off.1; } }
        more.bend(layer.id, frame.max(0.0), &mut pts);
        let alpha = s.opacity;
        let part = crate::plus::reveal_at(s, frame.max(0.0));
        // الخط يرسم نفسه: التعبئة تطلع بهدوء بآخر الرسم
        let drawn = part.map_or(1.0, |r| ((r.1 - r.0 - 0.85) / 0.15).clamp(0.0, 1.0));
        if let Some(fill) = s.fill.filter(|_| drawn > 0.0) {
            let alpha = alpha * drawn;
            if pts.len() >= 3 {
                if let Some(g) = s.gradient {
                    let vp: Vec<(f32, f32)> = pts.iter().map(|(x, y, _)| view.map_or((*x, *y), |v| v.apply(*x, *y))).collect();
                    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
                    for (x, y) in &vp { x0 = x0.min(*x); y0 = y0.min(*y); x1 = x1.max(*x); y1 = y1.max(*y); }
                    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                    let (a, b) = if g.pattern > 0 {
                        let (dx, dy) = (g.angle.to_radians().cos(), g.angle.to_radians().sin());
                        let o = pts[0];
                        let o2 = (o.0 + dx * g.size.max(1.0), o.1 + dy * g.size.max(1.0));
                        let m = |q: (f32, f32)| view.map_or(q, |v| v.apply(q.0, q.1));
                        (m((o.0, o.1)), m(o2))
                    } else if let Some(l) = g.line {
                        let f = best_fit(&s.points, &pts);
                        let m = |q: (f32, f32)| view.map_or(q, |v| v.apply(q.0, q.1));
                        (m(f.apply(l[0], l[1])), m(f.apply(l[2], l[3])))
                    } else if g.radial { ((cx, cy), (cx + ((x1 - x0).max(y1 - y0)) / 2.0, cy)) } else {
                        let (dx, dy) = (g.angle.to_radians().cos(), g.angle.to_radians().sin());
                        let r = ((x1 - x0) * dx.abs() + (y1 - y0) * dy.abs()) / 2.0;
                        ((cx - dx * r, cy - dy * r), (cx + dx * r, cy + dy * r))
                    };
                    if g.mid_n > 0 && g.pattern == 0 {
                        out.push(ITEM_STOPS); out.push(g.mid_n as f32);
                        for m in g.mid.iter().take(g.mid_n as usize) { out.push(m.0); push_color(out, m.1); }
                        *count += 1;
                    }
                    out.push(ITEM_GRAD); out.push(if g.pattern > 0 { 1.0 + g.pattern as f32 } else if g.radial { 1.0 } else { 0.0 });
                    push_color(out, g.color2);
                    out.extend_from_slice(&[a.0, a.1, b.0, b.1]);
                    *count += 1;
                }
                let lit = if s.shade.is_none() { more.shade(&pts).map(|(v, color)| crate::model::Shade { soft: v[0], dx: v[1], dy: v[2], blur: v[3], color }) } else { None };
                if let Some(h) = s.shade.or(lit) {
                    let (z, d) = view.map_or((1.0, (h.dx, h.dy)), |v| {
                        let (o, e, k) = (v.apply(0.0, 0.0), v.apply(h.dx, h.dy), v.apply(1.0, 0.0));
                        ((k.0 - o.0).hypot(k.1 - o.1), (e.0 - o.0, e.1 - o.1))
                    });
                    out.extend_from_slice(&[ITEM_SHADE, h.soft * z, d.0, d.1, h.blur * z]);
                    push_color(out, h.color);
                    *count += 1;
                }
                out.extend_from_slice(&[ITEM_POLY, *li as f32, s.id as f32]);
                push_color(out, more.color(fill));
                out.extend_from_slice(&[alpha, *blend, pts.len() as f32]);
                for (x, y, _) in &pts {
                    let (x, y) = view.map_or((*x, *y), |v| v.apply(*x, *y));
                    out.push(x);
                    out.push(y);
                }
                *count += 1;
                for (run, w, color) in more.rim(&pts) {
                    let poly: Vec<(f32, f32)> = stroke::outline_caps(Brush::Ink, w, &run, &[], false).into_iter().map(|(x, y)| view.map_or((x, y), |v| v.apply(x, y))).collect();
                    push_poly(out, *li, s.id, color, alpha, *blend, &poly);
                    *count += 1;
                }
            }
        }
        if let Some(x) = s.plus.as_deref().filter(|x| s.fill.is_some() && drawn > 0.0 && pts.len() >= 3 && (!x.dots.is_empty() || x.halftone.is_some())) {
            let flat: Vec<(f32, f32)> = pts.iter().map(|p| view.map_or((p.0, p.1), |v| v.apply(p.0, p.1))).collect();
            if !x.dots.is_empty() {
                let f = best_fit(&s.points, &pts); let f = view.map_or(f, |v| v.mul(&f));
                for d in &x.dots {
                    let (a, b) = (f.apply(d.x, d.y), f.apply(d.x + d.r.max(1.0), d.y));
                    out.extend_from_slice(&[ITEM_GRAD, 1.0]); push_color(out, d.color & 0x00FF_FFFF);
                    out.extend_from_slice(&[a.0, a.1, b.0, b.1]); *count += 1;
                    push_poly(out, *li, s.id, d.color, alpha * drawn, *blend, &flat); *count += 1;
                }
            }
            if let Some(h) = &x.halftone {
                let zoom = view.map_or(1.0, |v| { let (o, k) = (v.apply(0.0, 0.0), v.apply(1.0, 0.0)); (k.0 - o.0).hypot(k.1 - o.1) });
                for (c, r) in crate::plus::halftone(h, &flat, zoom) {
                    let n = if r < 2.0 { 6 } else { 12 };
                    let dot: Vec<(f32, f32)> = (0..n).map(|i| { let (s, k) = (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); (c.0 + k * r, c.1 + s * r) }).collect();
                    push_poly(out, *li, s.id, h.color, alpha * drawn, *blend, &dot); *count += 1;
                }
            }
        }
        if parts != Parts::Fills && s.width > 0.05 && ((s.color >> 24) & 0xFF) > 0 {
            let mut pts = pts;
            if s.closed && pts.len() > 2 {
                pts.push(pts[0]);
            }
            if let Some((a, b)) = part { pts = crate::plus::cut_line(&pts, a, b); if pts.len() < 2 { continue; } }
            let mut width = s.width;
            let mut mul = vec![];
            if !layer.line_mods.is_empty() { crate::model::apply_line_mods(mods, *fi, s.id, &mut pts, &mut width, &mut mul); }
            // نمط متقطع/منقّط: الخط يطلع قطع، كل قطعة مضلع لوحدها
            let pieces = if layer.line_mods.is_empty() { None } else { crate::model::dash_split(&layer.line_mods, &pts, width) };
            let pieces = pieces.unwrap_or_else(|| vec![pts]);
            let one = pieces.len() == 1;
            let mut colored: Vec<(Vec<(f32, f32, f32)>, u32, bool)> = vec![];
            for piece in pieces {
                match more.gradient(s.id, &piece) {
                    Some(parts) => colored.extend(parts.into_iter().map(|(p, c)| (p, c, false))),
                    None => colored.push((piece, s.color, one)),
                }
            }
            for (piece, color, one) in colored {
                let poly = stroke::outline_caps(s.brush, width, &piece, if one { &mul } else { &[] }, s.flat_caps && (!s.closed || part.is_some()));
                let tex = s.brush.texture();
                if tex > 0 { out.extend_from_slice(&[ITEM_TEX, tex as f32]); *count += 1; }
                out.extend_from_slice(&[ITEM_POLY, *li as f32, s.id as f32]);
                push_color(out, more.color(color));
                out.extend_from_slice(&[alpha, *blend, poly.len() as f32]);
                for (x, y) in poly {
                    let (x, y) = view.map_or((x, y), |v| v.apply(x, y));
                    out.push(x);
                    out.push(y);
                }
                *count += 1;
            }
        }
    }
}

static SERIAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// للفحص: يحسب بخيط واحد مثل قبل.
pub fn set_serial(v: bool) { SERIAL.store(v, std::sync::atomic::Ordering::Relaxed); }
fn serial() -> bool { SERIAL.load(std::sync::atomic::Ordering::Relaxed) }

fn draw_some(doc: &Document, frame: f32, only_layer: Option<Id>, cast: Option<&std::collections::HashSet<Id>>) -> Vec<f32> {
    let mut more = crate::more::Draw::for_doc(doc);
    let frame = more.m.time(frame);
    let ctx = frame_ctx(doc, frame);
    let fi = frame.max(0.0).floor() as u32;
    let mut out = vec![0.0f32];
    let mut count = 0u32;
    // الكاميرا: إطار سالب (تحرير الهيكل) يعرض بدون كاميرا.
    let cam = if frame >= 0.0 && cast.is_none() { crate::fx::camera_at(doc, &ctx.pose, frame) } else { [0.0, 0.0, 1.0, 0.0] };
    let particles: Vec<&crate::fx::Particles> = if frame >= 0.0 && only_layer.is_none() {
        doc.fx.iter().filter_map(|f| if let crate::fx::Fx::Particles(p) = f { Some(p) } else { None })
            .filter(|p| cast.map_or(true, |c| p.bone.is_some() && p.layer.map_or(true, |l| c.contains(&l)))).collect()
    } else {
        vec![]
    };
    let emit = |out: &mut Vec<f32>, count: &mut u32, li: f32, p: &crate::fx::Particles, view: Option<Affine>| {
        for (col, a, pts) in crate::fx::particle_polys(doc, &ctx.world, p, frame) {
            out.extend_from_slice(&[ITEM_POLY, li, 0.0]);
            push_color(out, col);
            out.extend_from_slice(&[a, 0.0, pts.len() as f32]);
            for (x, y) in pts {
                let (x, y) = view.map_or((x, y), |v| v.apply(x, y));
                out.push(x);
                out.push(y);
            }
            *count += 1;
        }
    };
    let cam_z = if frame >= 0.0 && cast.is_none() { ctx.pose.camera_z } else { 0.0 };
    let mut order = draw_order(&ctx.pose);
    // بالعمق ثلاثي الأبعاد: الأبعد ينرسم أول (ترتيب ثابت للمتساوين)
    if doc.layers.iter().any(|l| l.z3d != 0.0) {
        order.sort_by(|a, b| doc.layers[*b].z3d.fcmp(&doc.layers[*a].z3d));
    }
    // عمق متحرك: الطبقة الي تقرب تصير قدام لوحدها، وتبدل أماكنها ويا الطبقات الي إلها عمق بس
    let near: Vec<(usize, f32)> = order.iter().enumerate().filter_map(|(k, &li)| Some((k, crate::plus::depth_at(&doc.layers[li], frame.max(0.0))?))).collect();
    if near.len() > 1 {
        let mut by: Vec<(usize, f32)> = near.iter().map(|&(k, d)| (order[k], d)).collect();
        by.sort_by(|a, b| a.1.fcmp(&b.1));
        for (&(k, _), (li, _)) in near.iter().zip(by) { order[k] = li; }
    }
    let flags = if doc.meta.contains_key("layer_flags") && frame >= 0.0 { crate::moho_extras::layer_flags(doc) } else { Default::default() };
    // وضع العظام لكل تأخير مختلف ينحسب مرة وحدة
    let mut late: std::collections::HashMap<u32, FrameCtx> = Default::default();
    for f in flags.values() { let o = f.offset.round() as i32; if o != 0 { late.entry(o as u32).or_insert_with(|| frame_ctx(doc, (frame - o as f32).max(0.0))); } }
    let mut backs: Vec<&GroupBack> = if only_layer.is_none() { doc.backs.iter().filter(|b| cast.map_or(true, |c| b.layers.iter().any(|l| c.contains(l)))).collect() } else { vec![] };
    // (طبقة، خيال مجموعتها)
    let mut ghosts: Vec<(usize, &GroupBack)> = vec![];
    for &li in &order {
        let layer = &doc.layers[li];
        // خيال المجموعة ينرسم قبل أول طبقة ظاهرة منها
        if !backs.is_empty() && layer.visible && ctx.pose.layer_opacity[li] > 0.0 {
            backs.retain(|b| {
                if !b.layers.contains(&layer.id) { return true; }
                ghosts.push((li, *b));
                false
            });
        }
    }
    let one = |li: usize, more: &mut crate::more::Draw, out: &mut Vec<f32>, count: &mut u32| {
        let layer = &doc.layers[li];
        for (_, b) in ghosts.iter().filter(|g| g.0 == li) {
            let (items, n) = group_back(doc, &ctx, b, li, fi, cam, cam_z);
            out.extend(items);
            *count += n;
        }
        if !layer.visible || only_layer.map_or(false, |o| o != layer.id) || cast.map_or(false, |c| !c.contains(&layer.id)) || crate::fx::passed(doc, cam_z, crate::fx::depth_of(doc, layer.id), layer.z3d) {
            return;
        }
        let flag = flags.get(&layer.id).copied().unwrap_or_default();
        let shift = flag.offset.round() as i32;
        let (full, full_frame, full_fi) = (&ctx, frame, fi);
        let ctx = late.get(&(shift as u32)).unwrap_or(full);
        let (frame, fi) = if shift != 0 { let f = (full_frame - shift as f32).max(0.0); (f, f as u32) } else { (full_frame, full_fi) };
        let view = if flag.no_camera { None } else { crate::fx::view_matrix_3d(doc, cam, cam_z, crate::fx::depth_of(doc, layer.id), layer.z3d) };
        let lop = ctx.pose.layer_opacity[li];
        let blend = blend_code(layer.blend);
        if lop <= 0.0 {
            return;
        }
        more.prepare(doc, ctx, li, frame);
        if more.on && more.m.contact.contains(&layer.id) {
            if let Some(e) = crate::more::contact(&layer_shapes(doc, ctx, li, fi, view)) {
                out.extend_from_slice(&[ITEM_LAYER, li as f32, lop, 0.0]);
                push_poly(out, li, 0, 0x5A000000, 1.0, 0.0, &e);
                *count += 2;
            }
        }
        out.extend_from_slice(&[ITEM_LAYER, li as f32, lop, blend]);
        *count += 1;
        let soft = more.blur(layer.z3d);
        if soft > 0.3 && layer.effects.is_empty() {
            out.extend_from_slice(&[ITEM_FX, 1.0]);
            out.extend_from_slice(&crate::model::LayerFx::Blur { radius: soft }.encode_at(frame.max(0.0)));
            *count += 1;
        }
        let hook_off = if layer.hook_to.is_some() { doc.hook_offset(layer, frame.max(0.0)) } else { (0.0, 0.0) };
        let lmove = layer_motion(layer, ctx.pose.layer_move[li]);
        if !layer.effects.is_empty() {
            out.extend_from_slice(&[ITEM_FX, layer.effects.len() as f32]);
            for (k, e) in layer.effects.iter().enumerate() {
                if layer.effects_off.get(k).copied().unwrap_or(false) { out.extend_from_slice(&[0.0; 7]); } else { out.extend_from_slice(&e.encode_at(frame.max(0.0))); }
            }
            *count += 1;
        }
        // القناع وأقنعة القناع (قناع جوّا قناع مثل البؤبؤ جوّا العين جوّا الوجه): كل قناع يتقاطع ويا الي قبله
        let mut cur = layer.clip.and_then(|c| doc.layer_index(c));
        let mut inv = layer.clip_invert;
        let mut depth = 0;
        while let Some(mi) = cur {
            if depth >= 4 || mi == li { break; }
            let mview = crate::fx::view_matrix_3d(doc, cam, cam_z, crate::fx::depth_of(doc, doc.layers[mi].id), doc.layers[mi].z3d);
            let mut polys = mask_shapes(doc, &ctx, mi, fi, mview);
            if depth == 0 {
                for a in layer.clip_add.iter().filter_map(|a| doc.layer_index(*a)).filter(|a| *a != li && *a != mi) {
                    polys.extend(mask_shapes(doc, &ctx, a, fi, mview));
                }
                for sub in layer.clip_sub.iter().filter_map(|a| doc.layer_index(*a)).filter(|a| *a != li) {
                    let holes = mask_shapes(doc, &ctx, sub, fi, mview);
                    if !holes.is_empty() { push_mask(out, li, true, holes); *count += 1; }
                }
            }
            push_mask(out, li, inv, polys);
            *count += 1;
            // خط القناع المستثنى يبقى كامل السماكة فوق المقنّع (مثل خط الحذاء حوالي النعل بموهو)
            if !inv {
                let adds = if depth == 0 { &layer.clip_add[..] } else { &[] };
                let mut lines = vec![];
                for m in std::iter::once(mi).chain(adds.iter().filter_map(|a| doc.layer_index(*a))).filter(|m| *m != li && doc.layers[*m].mask_no_lines) {
                    let all = shapes(doc, &ctx, m, fi, mview, Parts::Lines);
                    // طبقة خطوط بس قناعها خطوطها نفسها
                    if !shapes(doc, &ctx, m, fi, mview, Parts::Fills).is_empty() { lines.extend(all); }
                }
                if !lines.is_empty() { push_mask(out, li, true, lines); *count += 1; }
            }
            let m = &doc.layers[mi];
            cur = m.clip.and_then(|c| doc.layer_index(c));
            inv = m.clip_invert;
            depth += 1;
        }
        match layer.kind {
            LayerKind::Draw => {
                let src = cell_source(doc, layer);
                let Some(ci) = Document::cell_index_at(src, fi) else { return };
                let how = Emit { more: &more, li, layer, frame, fi, view, lmove, hook_off, blend };
                let plus = layer.plus.as_deref();
                if let Some(t) = plus.filter(|p| p.patch != 0 && p.patch != layer.id).and_then(|p| doc.layer_index(p.patch)) {
                    // رقعة المفصل: تعبئة الطبقة الهدف فقط، مقصوصة على شكل الرقعة، فتغطي خط الحد بين القطعتين
                    let own = shapes(doc, &ctx, li, fi, view, Parts::Fills);
                    let tl = &doc.layers[t]; let ts = cell_source(doc, tl);
                    if let (false, Some(tc)) = (own.is_empty(), Document::cell_index_at(ts, fi)) {
                        push_mask(out, li, false, own); *count += 1;
                        let tv = crate::fx::view_matrix_3d(doc, cam, cam_z, crate::fx::depth_of(doc, tl.id), tl.z3d);
                        let to = if tl.hook_to.is_some() { doc.hook_offset(tl, frame.max(0.0)) } else { (0.0, 0.0) };
                        let how = Emit { more: &more, li, layer: tl, frame, fi, view: tv, lmove: layer_motion(tl, ctx.pose.layer_move[t]), hook_off: to, blend };
                        emit_strokes(doc, &ctx, &how, &ts.cells[tc].strokes, ts, Parts::Fills, out, count);
                    }
                } else if let Some(gap) = plus.map(|p| p.liquid).filter(|g| *g > 0.0) {
                    emit_liquid(doc, &ctx, &how, &src.cells[ci].strokes, src, gap, out, count);
                } else {
                    let shaped = if more.on { more.m.shaped(layer.id, src, ci, frame.max(0.0)) } else { None };
                    emit_strokes(doc, &ctx, &how, shaped.as_deref().unwrap_or(&src.cells[ci].strokes), src, Parts::Both, out, count);
                }
                if let Some(o) = plus.and_then(|p| p.solid.as_ref()) {
                    for (c, pts) in crate::plus::solid_faces(o, frame.max(0.0)) {
                        let pts: Vec<(f32, f32)> = pts.iter().map(|p| how.put(p.0, p.1)).collect();
                        // حافة رفيعة بنفس اللون تسد الفراغ الشعري بين الأوجه
                        let (k, w) = if o.outline > 0.0 { (0xFF1E1A22, o.outline) } else { (c, 0.8) };
                        let mut ring: Vec<(f32, f32, f32)> = pts.iter().map(|p| (p.0, p.1, 1.0)).collect(); ring.push(ring[0]);
                        for (c, p) in [(c, pts), (k, stroke::outline_caps(Brush::Ink, w, &ring, &[], false))] { push_poly(out, li, 0, c, 1.0, blend, &p); *count += 1; }
                    }
                }
                for p in particles.iter().filter(|p| p.layer == Some(layer.id)) {
                    emit(out, count, li as f32, p, view);
                }
            }
            LayerKind::Image => {
                let Some(img) = &layer.image else { return };
                let Some(r) = region_of(img, ctx.pose.layer_region[li]) else { return };
                let bent = crate::plus::deform(doc, &ctx, layer, frame);
                let soft = bent.as_ref().map(|d| {
                    // صورة بشبكة حرة أو منحني: شبكة كثيفة بوضع الراحة، تنسحب وبعدها العظام تشيلها
                    let mut m = img.mesh.clone().unwrap_or_else(|| {
                        let bi = layer.bone.and_then(|b| doc.bone_index(b));
                        let im = image_matrix(doc, &ctx, layer, img, r); let im = bi.and_then(|i| ctx.skin[i].invert()).map_or(im, |v| v.mul(&im));
                        const N: u32 = 20;
                        let rest = (0..=N).flat_map(|j| (0..=N).map(move |i| (i, j))).map(|(i, j)| { let q = im.apply(r[2] * i as f32 / N as f32, r[3] * j as f32 / N as f32); [q.0, q.1] }).collect::<Vec<_>>();
                        let skin = layer.bone.map_or(vec![], |b| vec![SkinW::two(b, 1.0, 0, 0.0); rest.len()]);
                        ImageMesh { cols: N, rows: N, rest, skin, rigid: vec![], us: vec![], vs: vec![] }
                    });
                    for p in m.rest.iter_mut() { let q = d.apply(p[0], p[1]); *p = [q.0, q.1]; }
                    m
                });
                if let Some(mesh) = soft.as_ref().or(img.mesh.as_ref()) {
                    let mut posed = posed_mesh(doc, &ctx, mesh);
                    for (lt, offs) in parent_cages(doc, layer, frame.max(0.0)) { for p in posed.iter_mut() { *p = lt.deform(&offs, p.0, p.1); } }
                    let (mut cols, mut rows) = (mesh.cols, mesh.rows);
                    // خطوط شبكة غير متساوية: الرسام يريدها متساوية
                    if !mesh.us.is_empty() || !mesh.vs.is_empty() { (cols, rows, posed) = crate::pro::resample(mesh, &posed); }
                    out.extend_from_slice(&[ITEM_MESH, li as f32, img.asset as f32, 1.0, blend, r[0], r[1], r[2], r[3], cols as f32, rows as f32]);
                    for (x, y) in posed {
                        // حركة الطبقة والخطاف تشيل الصورة المثنية مثل ما تشيل الصورة العادية
                        let (x, y) = if soft.is_some() { let (x, y) = lmove.as_ref().map_or((x, y), |m| m.apply(x, y)); (x + hook_off.0, y + hook_off.1) } else { (x, y) };
                        let (x, y) = view.map_or((x, y), |v| v.apply(x, y));
                        out.push(x); out.push(y);
                    }
                    *count += 1;
                    return;
                }
                let m = image_matrix(doc, &ctx, layer, img, r);
                let m = if let Some(lm) = &lmove { lm.mul(&m) } else { m };
                let m = if hook_off != (0.0, 0.0) { Affine::translate(hook_off.0, hook_off.1).mul(&m) } else { m };
                let m = view.map_or(m, |v| v.mul(&m));
                out.extend_from_slice(&[ITEM_IMAGE, li as f32, img.asset as f32, 1.0, blend, r[0], r[1], r[2], r[3]]);
                out.extend_from_slice(&m.to_array());
                *count += 1;
                for p in particles.iter().filter(|p| p.layer == Some(layer.id)) {
                    emit(out, count, li as f32, p, view);
                }
            }
        }
        };
    // المشهد الثقيل: كل نواة تاخذ طبقات، والنتائج تنجمع بنفس الترتيب. الجسيمات محاكاتها محفوظة بالخيط نفسه، فتبقى بخيط واحد.
    let heavy = || doc.layers.iter().filter(|l| l.visible).map(|l| cell_source(doc, l)).filter_map(|l| Document::cell_index_at(l, fi).map(|c| l.cells[c].strokes.iter().map(|s| s.points.len()).sum::<usize>())).sum::<usize>() > 16000;
    let hands = if only_layer.is_none() && particles.is_empty() && !serial() && order.len() > 3 && heavy() { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) } else { 1 };
    if hands > 1 {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let work = |mut more: crate::more::Draw| {
            let mut mine = vec![];
            loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&li) = order.get(k) else { break mine };
                let (mut o, mut c) = (vec![], 0);
                one(li, &mut more, &mut o, &mut c);
                mine.push((k, o, c));
            }
        };
        let done: Vec<Vec<(usize, Vec<f32>, u32)>> = std::thread::scope(|sc| {
            let others: Vec<_> = (1..hands).map(|_| { let m = more.clone(); let work = &work; sc.spawn(move || work(m)) }).collect();
            let first = work(more.clone());
            std::iter::once(first).chain(others.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))).collect()
        });
        let mut all: Vec<(usize, Vec<f32>, u32)> = done.into_iter().flatten().collect();
        all.sort_by_key(|x| x.0);
        out.reserve(all.iter().map(|x| x.1.len()).sum());
        for (_, o, c) in all { out.extend_from_slice(&o); count += c; }
    } else {
        for &li in &order { one(li, &mut more, &mut out, &mut count); }
    }
    if more.on && only_layer.is_none() && cast.is_none() && frame >= 0.0 && !more.m.events.is_empty() {
        let view = crate::fx::view_matrix(doc, cam, 1.0);
        out.extend_from_slice(&[ITEM_LAYER, doc.layers.len() as f32, 1.0, 0.0]);
        count += 1;
        for (pts, a) in crate::more::dust(&more.m, frame) {
            let pts: Vec<(f32, f32)> = pts.into_iter().map(|(x, y)| view.map_or((x, y), |v| v.apply(x, y))).collect();
            push_poly(&mut out, doc.layers.len(), 0, 0xFFB9A58A, a, 0.0, &pts);
            count += 1;
        }
    }
    // جسيمات بدون طبقة (أو طبقتها مخفية/محذوفة) فوق كل شيء.
    let top: Vec<_> = particles.iter().filter(|p| p.layer.map_or(true, |l| doc.layer(l).map_or(true, |x| !x.visible))).collect();
    if !top.is_empty() {
        out.extend_from_slice(&[ITEM_LAYER, doc.layers.len() as f32, 1.0, 0.0]);
        count += 1;
        let view = crate::fx::view_matrix(doc, cam, 1.0);
        for p in top {
            emit(&mut out, &mut count, doc.layers.len() as f32, p, view);
        }
    }
    out[0] = count as f32;
    out
}

/// حركة المشهد الي تشيل كل شخصية: بملفات موهو طبقة الشخصية كلها تمشي (مو عظامها)، فعظامها لازم تنرسم وتنلمس بمكان الرسمة الظاهر.
/// لكل هيكل ناخذ الحركة المشتركة لأغلب طبقاته. فارغ = ماكو طبقات متحركة.
pub fn bone_carry(doc: &Document, ctx: &FrameCtx) -> Vec<Affine> {
    const STILL: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
    if ctx.pose.layer_move.iter().all(|m| *m == STILL) { return vec![]; }
    let root = |mut i: usize| { for _ in 0..512 { match doc.bones[i].parent.and_then(|p| doc.bone_index(p)) { Some(p) => i = p, None => break } } i };
    let roots: Vec<usize> = (0..doc.bones.len()).map(root).collect();
    let owner = |r: usize| doc.bones[r].owner.as_deref().filter(|o| !o.is_empty());
    let mut votes: HashMap<usize, Vec<(Affine, usize)>> = HashMap::new();
    for (li, l) in doc.layers.iter().enumerate() {
        let by_skin = || l.cells.iter().flat_map(|c| &c.strokes).find_map(|s| s.skin.as_ref()?.first()).map(|w| w.b0).filter(|b| *b != 0);
        let Some(b) = by_skin().or(l.bone).and_then(|b| doc.bone_index(b)) else { continue };
        let m = layer_motion(l, ctx.pose.layer_move[li]).unwrap_or_default();
        let v = votes.entry(roots[b]).or_default();
        let same = |a: &Affine| a.to_array().iter().zip(m.to_array()).enumerate().all(|(i, (x, y))| (x - y).abs() < if i < 4 { 1e-3 } else { 0.5 });
        match v.iter_mut().find(|x| same(&x.0)) { Some(x) => x.1 += 1, None => v.push((m, 1)) }
    }
    let best = |r: usize| votes.get(&r).and_then(|v| v.iter().max_by_key(|x| x.1)).copied();
    // هيكل ما يحرك رسم (عظام تحكم) يمشي ويا أكبر هيكل لنفس الشخصية
    let with = |r: usize| best(r).or_else(|| { let o = owner(r)?; votes.keys().filter(|k| owner(**k) == Some(o)).filter_map(|k| best(*k)).max_by_key(|x| x.1) }).map_or(Affine::IDENTITY, |x| x.0);
    let mut memo: HashMap<usize, Affine> = HashMap::new();
    roots.iter().map(|r| *memo.entry(*r).or_insert_with(|| with(*r))).collect()
}

/// مكان كل عظمة مثل ما يبين على الشاشة (الهيكل + حركة طبقة الشخصية).
pub fn shown_world(doc: &Document, ctx: &FrameCtx) -> Vec<Affine> {
    let c = bone_carry(doc, ctx);
    if c.is_empty() { return ctx.world.clone(); }
    ctx.world.iter().zip(&c).map(|(w, m)| m.mul(w)).collect()
}

/// تراكب العظام للواجهة: [n, لكل عظمة: id, x0,y0,x1,y1, لون(2), عمق].
pub fn bones_overlay(doc: &Document, frame: f32) -> Vec<f32> {
    let ctx = frame_ctx(doc, frame);
    let world = shown_world(doc, &ctx);
    // العظام المخفية (مثل عظام موهو «الخجولة») ما تنرسم، وعظام التحكم الذكية بلون فيروزي مثل موهو
    let shown: Vec<usize> = (0..doc.bones.len()).filter(|&i| !doc.bones[i].hidden).collect();
    let mut out = vec![shown.len() as f32];
    for i in shown {
        let b = &doc.bones[i];
        let ((x0, y0), (x1, y1)) = rig::bone_segment(doc, &world, i);
        out.extend_from_slice(&[b.id as f32, x0, y0, x1, y1]);
        let smart = doc.smart_bones.iter().any(|s| s.bone == b.id);
        push_color(&mut out, if smart { 0xFF16B8C8 } else if b.color == 0 { 0xFF9B2C7A } else { b.color });
        let mut depth = 0.0;
        let mut cur = b.parent;
        while let Some(p) = cur {
            depth += 1.0;
            if depth > 64.0 {
                break;
            }
            cur = doc.bone(p).and_then(|x| x.parent);
        }
        out.push(depth);
    }
    out
}

/// أعلى عنصر تحت نقطة: (layer id, stroke id أو 0 لجزء صورة).
pub fn pick(doc: &Document, frame: f32, x: f32, y: f32, tol: f32, only_unlocked: bool) -> Option<(Id, Id)> {
    let ctx = frame_ctx(doc, frame);
    let fi = frame.max(0.0).floor() as u32;
    for (li, layer) in doc.layers.iter().enumerate().rev() {
        if !layer.visible || (only_unlocked && layer.locked) {
            continue;
        }
        match layer.kind {
            LayerKind::Draw => {
                let Some(ci) = Document::cell_index_at(layer, fi) else { continue };
                for s in layer.cells[ci].strokes.iter().rev() {
                    let pts: Vec<(f32, f32)> = posed_points(doc, &ctx, layer, s).into_iter().map(|(x, y, _)| (x, y)).collect();
                    if stroke::hit(&pts, s.width * 0.5, s.fill.is_some(), x, y, tol) {
                        return Some((layer.id, s.id));
                    }
                }
            }
            LayerKind::Image => {
                let Some(img) = &layer.image else { continue };
                let Some(r) = region_of(img, ctx.pose.layer_region[li]) else { continue };
                let m = image_matrix(doc, &ctx, layer, img, r);
                if let Some(inv) = m.invert() {
                    let (u, v) = inv.apply(x, y);
                    if u >= 0.0 && v >= 0.0 && u <= r[2] && v <= r[3] {
                        return Some((layer.id, 0));
                    }
                }
            }
        }
    }
    None
}

/// حركة الطبقة نفسها بهالإطار (سحب، تكبير، دوران): التحديد لازم ينطبق على المكان الظاهر.
fn moved(doc: &Document, ctx: &FrameCtx, id: Id) -> Option<Affine> {
    let li = doc.layers.iter().position(|l| l.id == id)?;
    layer_motion(&doc.layers[li], ctx.pose.layer_move[li])
}

/// معرّفات الخطوط داخل مضلع لاسو (أغلب النقاط داخله) لطبقة.
pub fn lasso(doc: &Document, frame: f32, layer_id: Id, poly: &[(f32, f32)]) -> Vec<Id> {
    let ctx = frame_ctx(doc, frame);
    let fi = frame.max(0.0).floor() as u32;
    let Some(layer) = doc.layer(layer_id) else { return vec![] };
    let Some(ci) = Document::cell_index_at(layer, fi) else { return vec![] };
    let m = moved(doc, &ctx, layer_id);
    layer.cells[ci]
        .strokes
        .iter()
        .filter(|s| {
            let mut pts = posed_points(doc, &ctx, layer, s);
            if let Some(m) = &m { for p in &mut pts { (p.0, p.1) = m.apply(p.0, p.1); } }
            let inside = pts.iter().filter(|(x, y, _)| point_in_polygon(*x, *y, poly)).count();
            inside * 2 > pts.len()
        })
        .map(|s| s.id)
        .collect()
}

/// صندوق الخطوط المعروضة.
pub fn strokes_bbox(doc: &Document, frame: f32, layer_id: Id, ids: &[Id]) -> Option<(f32, f32, f32, f32)> { bbox_of(doc, frame, layer_id, ids, false) }
/// نفسه بس بعد حركة الطبقة: المكان الي يشوفه المستخدم.
pub fn shown_bbox(doc: &Document, frame: f32, layer_id: Id, ids: &[Id]) -> Option<(f32, f32, f32, f32)> { bbox_of(doc, frame, layer_id, ids, true) }
fn bbox_of(doc: &Document, frame: f32, layer_id: Id, ids: &[Id], shown: bool) -> Option<(f32, f32, f32, f32)> {
    let ctx = frame_ctx(doc, frame);
    let fi = frame.max(0.0).floor() as u32;
    let layer = doc.layer(layer_id)?;
    let ci = Document::cell_index_at(layer, fi)?;
    let mut b: Option<(f32, f32, f32, f32)> = None;
    let m = if shown { moved(doc, &ctx, layer_id) } else { None };
    for s in layer.cells[ci].strokes.iter().filter(|s| ids.is_empty() || ids.contains(&s.id)) {
        let hw = s.width * 0.5;
        for (x, y, _) in posed_points(doc, &ctx, layer, s) {
            let (x, y) = m.as_ref().map_or((x, y), |m| m.apply(x, y));
            b = Some(match b {
                None => (x - hw, y - hw, x + hw, y + hw),
                Some(c) => (c.0.min(x - hw), c.1.min(y - hw), c.2.max(x + hw), c.3.max(y + hw)),
            });
        }
    }
    b
}

#[cfg(test)]
mod back_tests {
    use crate::model::*;

    /// ظل المجموعة: القطع المتراكبة ما تغمق الظل، والظل ينرسم ورا المجموعة، والتحديد يطلع برا بمقداره بس.
    #[test]
    fn group_shadow_is_one_flat_silhouette() {
        let mut doc = Document::new("t", 200, 200, 12, 2);
        doc.background = 0xFFFF_FFFF;
        let mut ids = vec![];
        for (x0, x1) in [(40.0, 100.0), (80.0, 140.0)] {
            let id = doc.alloc();
            let sid = doc.alloc();
            let mut l = Layer::new_draw(id, "قطعة");
            l.cells[0].strokes = vec![crate::import::stroke(sid, &[(x0, 40.0), (x1, 40.0), (x1, 100.0), (x0, 100.0)], 0, 0.0, Some(0xFFFF_0000), true, 1.0)];
            doc.layers.push(l);
            ids.push(id);
        }
        let px = |d: &Document, x: usize, y: usize| { let b = crate::raster::rasterize(d, &super::draw_list(d, 0.0, None), &Default::default(), 1.0, true).px; let i = (y * 200 + x) * 4; [b[i], b[i + 1], b[i + 2]] };
        doc.backs = vec![GroupBack { layers: ids.clone(), dx: 0.0, dy: 30.0, blur: 0.0, grow: 0.0, color: 0x8000_0000 }];
        let (one, both) = (px(&doc, 50, 115), px(&doc, 90, 115));
        assert_eq!(one, both, "التراكب ما يغمق");
        assert!((one[0] as i32 - 127).abs() < 4, "{one:?}");
        assert_eq!(px(&doc, 90, 80), [255, 0, 0], "الظل ورا المجموعة");
        doc.backs = vec![GroupBack { layers: ids, dx: 0.0, dy: 0.0, blur: 0.0, grow: 6.0, color: 0xFF00_00FF }];
        assert_eq!(px(&doc, 70, 36), [0, 0, 255], "التحديد حوالي الحافة");
        assert_eq!(px(&doc, 70, 31), [255, 255, 255]);
        assert_eq!(px(&doc, 90, 70), [255, 0, 0]);
    }
}
