//! ميزات فوق الخطوط والطبقات: أنماط موحدة، خط يرسم نفسه، سُمك متحرك، نقاط لون، تنقيط،
//! رقعة مفصل، منحني، تدوير مجسم، شبكة حرة، سائل، عمق متحرك، ومجسمات OBJ.
//! كلها غير مدمّرة: الرسم الأصلي ما يتغير، والمشاريع القديمة ما تتأثر (الحقول اختيارية).
use crate::geom::{point_in_polygon, seg_dist2, Fcmp};
use crate::model::*;
use crate::render::FrameCtx;
use serde::{Deserialize, Serialize};

type P = (f32, f32);
type P3 = (f32, f32, f32);

fn none<T: PartialEq + Default>(v: &T) -> bool { *v == T::default() }
fn one() -> f32 { 1.0 }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct StrokePlus {
    /// النمط الموحد (0 = بدون): لونه يغلب لون الخط.
    #[serde(default, skip_serializing_if = "none")] pub style: Id,
    /// الخط يرسم نفسه: [إطار، بداية 0..1، نهاية 0..1].
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub reveal: Vec<[f32; 3]>,
    /// سُمك متحرك: [إطار، ضرب السُمك].
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub wide: Vec<[f32; 2]>,
    /// نقاط لون داخل التعبئة، تمشي ويا الشكل.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub dots: Vec<ColorDot>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub halftone: Option<Halftone>,
    /// معرف اللون المرتبط باللوحة للخط وللتعبئة (0 = بدون).
    #[serde(default, skip_serializing_if = "none")] pub link_line: u32,
    #[serde(default, skip_serializing_if = "none")] pub link_fill: u32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct ColorDot { pub x: f32, pub y: f32, pub r: f32, pub color: u32 }

/// نقاط مجلات: تكبر من `from` إلى `to` باتجاه الزاوية.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Halftone { pub color: u32, pub size: f32, #[serde(default)] pub angle: f32, #[serde(default)] pub from: f32, #[serde(default = "one")] pub to: f32 }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Style {
    pub id: Id, pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub line: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub fill: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub width: Option<f32>,
}

/// مفتاح شكل: بالإطار، أو بقيمة عصا التحكم (‎-1..1‎) إذا الأداة مربوطة بعصا.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ShapeKey { pub at: f32, pub pts: Vec<[f32; 2]> }

/// عصا تحرك الأداة بدل الخط الزمني.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Dial { pub id: Id, #[serde(default)] pub vertical: bool }

/// منحني: ينثني الرسم كله ويا خط واحد (ذيل، حبل، شعر) بدون عظام.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Curver { pub rest: Vec<[f32; 2]>, #[serde(default)] pub keys: Vec<ShapeKey>, #[serde(default, skip_serializing_if = "Option::is_none")] pub dial: Option<Dial> }

/// شبكة حرة: خطوط يرسمها المستخدم حوالي الوجه أو الفم، ونقاطها تسحب الصورة أو الرسم.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Warp { pub rest: Vec<[f32; 2]>, #[serde(default)] pub loops: Vec<u32>, #[serde(default)] pub keys: Vec<ShapeKey>, #[serde(default, skip_serializing_if = "Option::is_none")] pub dial: Option<Dial> }

/// تدوير مجسم: الرسم المسطح يندار كأنه على كرة (لفة راس).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Turn3 {
    pub rect: [f32; 4],
    /// بروز السطح نسبة لنص العرض.
    pub bulge: f32,
    /// بروز إضافي للطبقة (الخشم أعلى من الخد).
    #[serde(default)] pub lift: f32,
    /// [إطار، يمين/يسار بالدرجات، فوگ/جوه].
    #[serde(default)] pub keys: Vec<[f32; 3]>,
    /// عصا: س = يمين/يسار، ص = فوگ/جوه، وأقصى زاوية `max`.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub dial: Option<Id>,
    #[serde(default)] pub max: f32,
}

/// مجسم من ملف OBJ مرسوم بأوجه ملونة مع إضاءة.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Solid {
    pub verts: Vec<[f32; 3]>, pub faces: Vec<(Vec<u32>, u32)>,
    pub x: f32, pub y: f32, pub size: f32,
    #[serde(default)] pub keys: Vec<[f32; 3]>,
    #[serde(default)] pub outline: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct LayerPlus {
    /// رقعة مفصل: هاي الطبقة تغطي حدود المفصل بتعبئة الطبقة المختارة.
    #[serde(default, skip_serializing_if = "none")] pub patch: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub curver: Option<Curver>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub warp: Option<Warp>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub turn: Option<Turn3>,
    /// سائل: الأشكال القريبة تلتحم بمسافة هالقدر.
    #[serde(default, skip_serializing_if = "none")] pub liquid: f32,
    /// عمق متحرك [إطار، عمق]: الأكبر يصير قدام لوحده.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub depth: Vec<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub solid: Option<Solid>,
    /// مشوه أب: قفص هالطبقة يشوه هاي الطبقة هم (تسلسل مشوهات).
    #[serde(default, skip_serializing_if = "none")] pub under: Id,
}

/// عظام فيتروفيان: مجموعات عظام بديلة (إيد أمام/إيد جانب)، وحدة تشتغل والباقي يختفي ويا رسمه.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BoneSets { pub id: Id, pub name: String, pub options: Vec<BoneSet>, #[serde(default)] pub keys: Vec<[u32; 2]> }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct BoneSet { pub name: String, pub bones: Vec<Id> }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DocPlus {
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub styles: Vec<Style>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub bone_sets: Vec<BoneSets>,
    /// إعداد فيزياء الأجسام الأخيرة، حتى تنعاد بضغطة.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub bodies: Option<crate::bodies::Setup>,
    /// تبديل رسومات بعصا تحكم أو بزاوية عظمة.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub drives: Vec<crate::pro::Drive>,
}

pub fn at_keys<const N: usize>(ks: &[[f32; N]], f: f32) -> Option<[f32; N]> {
    let (a, b) = (ks.first()?, ks.last()?);
    if f <= a[0] { return Some(*a); }
    if f >= b[0] { return Some(*b); }
    let i = ks.partition_point(|k| k[0] <= f).clamp(1, ks.len() - 1);
    let (a, b) = (ks[i - 1], ks[i]);
    let t = ((f - a[0]) / (b[0] - a[0]).max(1e-6)).clamp(0.0, 1.0); let t = t * t * (3.0 - 2.0 * t);
    Some(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t))
}

/// يحط مفتاح بمكانه ويعوّض الي بنفس الإطار.
pub fn put_key<const N: usize>(ks: &mut Vec<[f32; N]>, k: [f32; N]) {
    ks.retain(|e| (e[0] - k[0]).abs() > 1e-3); ks.push(k); ks.sort_by(|a, b| a[0].fcmp(&b[0]));
}

pub fn shape_at(rest: &[[f32; 2]], keys: &[ShapeKey], dial: Option<Dial>, ctx: &FrameCtx, doc: &Document, frame: f32) -> Vec<[f32; 2]> {
    let v = match dial {
        Some(d) => doc.controllers.iter().position(|c| c.id == d.id).map_or(0.0, |i| ctx.pose.controllers[i][d.vertical as usize]),
        None => frame,
    };
    let ks: Vec<&ShapeKey> = keys.iter().filter(|k| k.pts.len() == rest.len()).collect();
    let (Some(a), Some(b)) = (ks.first(), ks.last()) else { return rest.to_vec() };
    if v <= a.at { return a.pts.clone(); }
    if v >= b.at { return b.pts.clone(); }
    let i = ks.partition_point(|k| k.at <= v).clamp(1, ks.len() - 1);
    let (a, b) = (ks[i - 1], ks[i]);
    let mut t = ((v - a.at) / (b.at - a.at).max(1e-6)).clamp(0.0, 1.0);
    if dial.is_none() { t = t * t * (3.0 - 2.0 * t); }
    a.pts.iter().zip(&b.pts).map(|(p, q)| [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]).collect()
}

/// الخط بألوان نمطه وسُمكه بهالإطار.
pub fn styled(doc: &Document, s: &Stroke, frame: f32) -> Option<Stroke> {
    let p = s.plus.as_ref()?;
    let st = (p.style != 0).then(|| doc.plus.as_ref()?.styles.iter().find(|x| x.id == p.style)).flatten();
    let k = at_keys(&p.wide, frame).map(|w| w[1].clamp(0.0, 50.0));
    if st.is_none() && k.is_none() { return None; }
    let mut t = s.clone();
    if let Some(st) = st {
        if let Some(c) = st.line { t.color = c; }
        if let (Some(c), true) = (st.fill, t.fill.is_some()) { t.fill = Some(c); }
        if let (Some(w), true) = (st.width, t.width > 0.0) { t.width = w; }
    }
    if let Some(k) = k { t.width *= k; }
    Some(t)
}

/// الجزء المرسوم من الخط بهالإطار (0..1). بدون مفاتيح: كله.
pub fn reveal_at(s: &Stroke, frame: f32) -> Option<(f32, f32)> {
    let r = at_keys(&s.plus.as_ref()?.reveal, frame)?;
    let (a, b) = (r[1].clamp(0.0, 1.0), r[2].clamp(0.0, 1.0));
    if a <= 0.0 && b >= 1.0 { None } else { Some((a.min(b), a.max(b))) }
}

/// يقص الخط حسب طوله الحقيقي.
pub fn cut_line(pts: &[P3], from: f32, to: f32) -> Vec<P3> {
    if to - from < 1e-5 || pts.len() < 2 { return vec![]; }
    let mut at = vec![0.0f32];
    for w in pts.windows(2) { at.push(at.last().unwrap() + (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)); }
    let len = *at.last().unwrap();
    if len <= 1e-6 { return vec![]; }
    let (a, b) = (from * len, to * len);
    let mid = |i: usize, d: f32| { let t = ((d - at[i]) / (at[i + 1] - at[i]).max(1e-6)).clamp(0.0, 1.0); let (p, q) = (pts[i], pts[i + 1]); (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t, p.2 + (q.2 - p.2) * t) };
    let seg = |d: f32| at.partition_point(|x| *x <= d).clamp(1, pts.len() - 1) - 1;
    let mut out = vec![mid(seg(a), a)];
    out.extend((0..pts.len()).filter(|&i| at[i] > a && at[i] < b).map(|i| pts[i]));
    out.push(mid(seg(b), b));
    out
}

/// نقاط التنقيط داخل الشكل: (مركز، نصف قطر). تصغر يم الحافة فما تطلع برا.
pub fn halftone(h: &Halftone, poly: &[P], zoom: f32) -> Vec<(P, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in poly { x0 = x0.min(p.0); y0 = y0.min(p.1); x1 = x1.max(p.0); y1 = y1.max(p.1); }
    if !(x1 > x0 && y1 > y0) { return vec![]; }
    // حد أعلى 1500 نقطة للشكل حتى الجهاز الضعيف ما يعلق
    let cell = (h.size.max(3.0) * zoom).max(((x1 - x0) * (y1 - y0) / 1500.0).sqrt());
    let a = h.angle.to_radians(); let dir = (a.cos(), a.sin());
    let reach = ((x1 - x0) * dir.0.abs() + (y1 - y0) * dir.1.abs()).max(1e-3);
    let mid = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let mut out = vec![];
    for r in 0..=((y1 - y0) / cell * 2.0) as i32 {
        let y = y0 + r as f32 * cell * 0.5;
        for c in 0..=((x1 - x0) / cell) as i32 {
            let x = x0 + (c as f32 + if r % 2 == 0 { 0.0 } else { 0.5 }) * cell;
            let t = (((x - mid.0) * dir.0 + (y - mid.1) * dir.1) / reach + 0.5).clamp(0.0, 1.0);
            let want = cell * 0.36 * (h.from + (h.to - h.from) * t).clamp(0.0, 1.0);
            if want < 0.3 || !point_in_polygon(x, y, poly) { continue; }
            let edge = (0..poly.len()).map(|i| { let (a, b) = (poly[i], poly[(i + 1) % poly.len()]); seg_dist2(x, y, a.0, a.1, b.0, b.1).0 }).fold(f32::MAX, f32::min).sqrt();
            let rad = want.min(edge);
            if rad >= 0.3 { out.push(((x, y), rad)); }
        }
    }
    out
}

/// منحنى ناعم يمر بكل النقاط.
fn smooth_curve(c: &[[f32; 2]], n: usize) -> Vec<P> {
    let k = c.len(); if k < 2 { return c.iter().map(|p| (p[0], p[1])).collect(); }
    let g = |i: isize| -> [f32; 2] {
        if i < 0 { [2.0 * c[0][0] - c[1][0], 2.0 * c[0][1] - c[1][1]] }
        else if i as usize >= k { [2.0 * c[k - 1][0] - c[k - 2][0], 2.0 * c[k - 1][1] - c[k - 2][1]] } else { c[i as usize] }
    };
    (0..=n).map(|j| {
        let u = j as f32 / n as f32 * (k - 1) as f32; let i = (u.floor() as usize).min(k - 2); let t = u - i as f32; let i = i as isize;
        let (a, b, d, e) = (g(i - 1), g(i), g(i + 1), g(i + 2));
        let f = |m: usize| 0.5 * (2.0 * b[m] + (d[m] - a[m]) * t + (2.0 * a[m] - 5.0 * b[m] + 4.0 * d[m] - e[m]) * t * t + (3.0 * b[m] - a[m] - 3.0 * d[m] + e[m]) * t * t * t);
        (f(0), f(1))
    }).collect()
}

/// تشويه طبقة جاهز لإطار: ينحسب مرة وينطبق على كل النقاط.
pub struct Deform { curve: Option<(Vec<P>, Vec<P>)>, warp: Option<(Vec<[f32; 2]>, Vec<[f32; 2]>, f32)>, turn: Option<([f32; 4], f32, f32, f32, f32)> }

pub fn deform(doc: &Document, ctx: &FrameCtx, layer: &Layer, frame: f32) -> Option<Deform> {
    let p = layer.plus.as_ref()?;
    let frame = frame.max(0.0);
    const SEG: usize = 48;
    let curve = p.curver.as_ref().filter(|c| c.rest.len() >= 2).map(|c| (smooth_curve(&c.rest, SEG), smooth_curve(&shape_at(&c.rest, &c.keys, c.dial, ctx, doc, frame), SEG))).filter(|c| c.0 != c.1);
    let warp = p.warp.as_ref().filter(|w| !w.rest.is_empty()).map(|w| {
        let now = shape_at(&w.rest, &w.keys, w.dial, ctx, doc, frame);
        (w.rest.clone(), now.iter().zip(&w.rest).map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect::<Vec<_>>(), 1.0)
    }).filter(|w| w.1.iter().any(|d| d[0] != 0.0 || d[1] != 0.0));
    let turn = p.turn.as_ref().and_then(|t| {
        let (yaw, pitch) = match t.dial.and_then(|d| doc.controllers.iter().position(|c| c.id == d)) {
            Some(i) => { let v = ctx.pose.controllers[i]; (v[0] * t.max, v[1] * t.max) }
            None => at_keys(&t.keys, frame).map_or((0.0, 0.0), |k| (k[1], k[2])),
        };
        (yaw != 0.0 || pitch != 0.0).then_some((t.rect, t.bulge, t.lift, yaw.to_radians(), pitch.to_radians()))
    });
    (curve.is_some() || warp.is_some() || turn.is_some()).then_some(Deform { curve, warp, turn })
}

impl Deform {
    pub fn apply(&self, x: f32, y: f32) -> P {
        let (mut x, mut y) = (x, y);
        if let Some((rest, off, _)) = &self.warp {
            // وزن كل نقطة بعكس مربع البعد: نقاط المستخدم تنلزم بالضبط، والبين بينها ينساب
            let (mut sx, mut sy, mut sw) = (0.0f32, 0.0f32, 0.0f32); let mut hit = None;
            for (r, o) in rest.iter().zip(off) {
                let d = (x - r[0]).powi(2) + (y - r[1]).powi(2);
                if d < 1e-4 { hit = Some(*o); break; }
                let w = 1.0 / (d * d); let w = w.min(1e8); sx += o[0] * w; sy += o[1] * w; sw += w;
            }
            let o = hit.unwrap_or(if sw > 0.0 { [sx / sw, sy / sw] } else { [0.0; 2] });
            x += o[0]; y += o[1];
        }
        if let Some((r, bulge, lift, yaw, pitch)) = &self.turn {
            let (hw, hh) = ((r[2] / 2.0).max(1.0), (r[3] / 2.0).max(1.0));
            let (cx, cy) = (r[0] + hw, r[1] + hh);
            let (u, v) = ((x - cx) / hw, (y - cy) / hh);
            let rr = u * u + v * v;
            if rr < 1.0 {
                let z = bulge * (1.0 - rr).sqrt() + lift;
                let (sy_, cy_) = yaw.sin_cos(); let (sp, cp) = pitch.sin_cos();
                let (tx, z2) = (u * cy_ + z * sy_, z * cy_ - u * sy_);
                let ty = v * cp + z2 * sp;
                // المحيط يبقى مكانه، والحركة تخف شوي شوي من النص للحافة: أي قطع مفاجئ يثني الحنچ والخدود مثل الخطّاف
                let e = 1.0 - rr;
                x = cx + hw * (u + (tx - u) * e); y = cy + hh * (v + (ty - v) * e);
            }
        }
        if let Some((a, b)) = &self.curve {
            let n = a.len() - 1;
            let (mut best, mut bi, mut bt) = (f32::MAX, 0usize, 0.0f32);
            for i in 0..n { let (d, t) = seg_dist2(x, y, a[i].0, a[i].1, a[i + 1].0, a[i + 1].1); if d < best { best = d; bi = i; bt = t; } }
            let frame = |c: &[P], i: usize, t: f32| {
                let (p, q) = (c[i], c[i + 1]);
                // عمودي ناعم: مزج اتجاه القطعة ويا جيرانها حتى ما يبين كسر
                let dir = |j: usize| { let j = j.min(n - 1); let v = (c[j + 1].0 - c[j].0, c[j + 1].1 - c[j].1); let l = v.0.hypot(v.1).max(1e-6); (v.0 / l, v.1 / l) };
                let (o, d) = if t < 0.5 { (dir(i.saturating_sub(1)), 0.5 - t) } else { (dir(i + 1), t - 0.5) };
                let m = dir(i); let v = (m.0 * (1.0 - d) + o.0 * d, m.1 * (1.0 - d) + o.1 * d); let l = v.0.hypot(v.1).max(1e-6);
                ((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t), (v.0 / l, v.1 / l))
            };
            let (o, d) = frame(a, bi, bt); let (o2, d2) = frame(b, bi, bt);
            let (vx, vy) = (x - o.0, y - o.1);
            let (along, side) = (vx * d.0 + vy * d.1, -vx * d.1 + vy * d.0);
            x = o2.0 + d2.0 * along - d2.1 * side; y = o2.1 + d2.1 * along + d2.0 * side;
        }
        (x, y)
    }
}

/// التحام سائل: نوسّع الأشكال، نجمعها، ونرجّعها لحجمها، فيبقى جسر ناعم بين القريبات.
pub fn melt(polys: &[Vec<P>], gap: f32) -> Vec<Vec<P>> {
    use i_overlay::core::{fill_rule::FillRule, overlay_rule::OverlayRule};
    use i_overlay::float::single::SingleFloatOverlay;
    let r = gap / 2.0;
    let ring = |p: &[P]| -> Vec<[f64; 2]> {
        let mut c: Vec<P3> = p.iter().map(|q| (q.0, q.1, 1.0)).collect(); if let Some(f) = c.first().copied() { c.push(f); }
        crate::stroke::outline_caps(Brush::Ink, r * 2.0, &c, &[], false).into_iter().map(|q| [q.0 as f64, q.1 as f64]).collect()
    };
    let to = |p: &[P]| -> Vec<[f64; 2]> { p.iter().map(|q| [q.0 as f64, q.1 as f64]).collect() };
    let back = |c: &[[f64; 2]]| -> Vec<P> { c.iter().map(|q| (q[0] as f32, q[1] as f32)).collect() };
    let polys: Vec<&Vec<P>> = polys.iter().filter(|p| p.len() >= 3).collect();
    if polys.is_empty() { return vec![]; }
    // كل شكل يتوسع لوحده بالبداية (الاتجاهات المختلفة ما تلغي بعضها)، وبعدين ينجمعون
    let mut grown: Vec<Vec<[f64; 2]>> = vec![];
    for p in &polys {
        let one = vec![to(p)].overlay(&vec![ring(p)], OverlayRule::Union, FillRule::NonZero);
        // الجزء الخارجي بس: الفتحات الداخلية تجي من حلقة التوسيع نفسها
        for sh in one { if let Some(o) = sh.into_iter().next() { grown.push(o); } }
    }
    let mut acc: Vec<Vec<Vec<[f64; 2]>>> = vec![vec![grown[0].clone()]];
    for g in &grown[1..] { let s: Vec<Vec<[f64; 2]>> = acc.iter().flatten().cloned().collect(); acc = s.overlay(&vec![g.clone()], OverlayRule::Union, FillRule::NonZero); }
    let mut out = vec![];
    for sh in &acc {
        let Some(o) = sh.first() else { continue };
        let edge = ring(&back(o));
        for q in vec![o.clone()].overlay(&vec![edge], OverlayRule::Difference, FillRule::NonZero) { if let Some(c) = q.first() { if c.len() >= 3 { out.push(back(c)); } } }
    }
    out
}

/// ترتيب العمق المتحرك (None = الطبقة ما بيها).
pub fn depth_at(l: &Layer, frame: f32) -> Option<f32> { at_keys(&l.plus.as_ref()?.depth, frame).map(|k| k[1]) }

/// العظام المطفية بهالإطار (وأبناؤها) من المجموعات البديلة.
pub fn off_bones(doc: &Document, frame: f32) -> Vec<bool> {
    let Some(p) = doc.plus.as_ref().filter(|p| !p.bone_sets.is_empty()) else { return vec![] };
    let fi = frame.max(0.0) as u32;
    let mut off = vec![false; doc.bones.len()];
    for s in &p.bone_sets {
        let on = s.keys.iter().filter(|k| k[0] <= fi).max_by_key(|k| k[0]).map_or(0, |k| k[1] as usize);
        for (i, o) in s.options.iter().enumerate() { if i != on { for b in &o.bones { if let Some(bi) = doc.bone_index(*b) { off[bi] = true; } } } }
    }
    for i in 0..off.len() {
        let mut c = doc.bones[i].parent; let mut n = 0;
        while let Some(p) = c.and_then(|p| doc.bone_index(p)) { if off[p] { off[i] = true; } c = doc.bones[p].parent; n += 1; if n > 512 { break; } }
    }
    off
}

/// يخفي طبقات العظام المطفية.
pub fn hide_off(doc: &Document, frame: f32, opacity: &mut [f32]) {
    let off = off_bones(doc, frame);
    if !off.iter().any(|o| *o) { return; }
    for (li, l) in doc.layers.iter().enumerate() {
        let b = l.bone.or_else(|| l.cells.iter().flat_map(|c| &c.strokes).find_map(|s| s.skin.as_ref()?.first()).map(|w| if w.w1 > w.w0 { w.b1 } else { w.b0 }));
        if b.and_then(|b| doc.bone_index(b)).is_some_and(|i| off[i]) { opacity[li] = 0.0; }
    }
}

/// يقرأ OBJ (وألوان MTL إذا موجودة). الإحداثيات تنضبط على مربع ‎-1..1‎.
pub fn read_obj(obj: &str, mtl: &str) -> Result<Solid, String> {
    const MAX: usize = 6000;
    let mut cols = std::collections::HashMap::new(); let mut name = "";
    for l in mtl.lines() {
        let mut w = l.split_whitespace();
        match w.next() {
            Some("newmtl") => name = w.next().unwrap_or(""),
            Some("Kd") => { let c: Vec<f32> = w.filter_map(|v| v.parse().ok()).collect(); if c.len() >= 3 { let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32; cols.insert(name, 0xFF000000 | b(c[0]) << 16 | b(c[1]) << 8 | b(c[2])); } }
            _ => {}
        }
    }
    let mut s = Solid { size: 300.0, ..Default::default() }; let mut col = 0xFFB9C4D6u32;
    for l in obj.lines() {
        let mut w = l.split_whitespace();
        match w.next() {
            Some("v") => { let c: Vec<f32> = w.filter_map(|v| v.parse().ok()).collect(); if c.len() < 3 || c.iter().any(|v| !v.is_finite()) { return Err("نقطة غير صالحة بملف OBJ".into()); } s.verts.push([c[0], c[1], c[2]]); }
            Some("usemtl") => col = cols.get(w.next().unwrap_or("")).copied().unwrap_or(0xFFB9C4D6),
            Some("f") => {
                let n = s.verts.len() as i64;
                let f: Vec<u32> = w.filter_map(|t| t.split('/').next()?.parse::<i64>().ok()).map(|i| if i < 0 { n + i } else { i - 1 }).filter(|i| *i >= 0 && *i < n).map(|i| i as u32).collect();
                if f.len() >= 3 { s.faces.push((f, col)); }
                if s.faces.len() > MAX { return Err(format!("المجسم ثقيل على الجوال (أكثر من {MAX} وجه). قلل أوجهه ببلندر وجرب مرة ثانية")); }
            }
            _ => {}
        }
    }
    if s.faces.is_empty() { return Err("ملف OBJ ما بيه أوجه".into()); }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for v in &s.verts { for k in 0..3 { lo[k] = lo[k].min(v[k]); hi[k] = hi[k].max(v[k]); } }
    let k = (0..3).map(|i| hi[i] - lo[i]).fold(1e-6f32, f32::max) / 2.0;
    for v in s.verts.iter_mut() { for i in 0..3 { v[i] = (v[i] - (lo[i] + hi[i]) / 2.0) / k; } }
    Ok(s)
}

/// أوجه المجسم بالإطار: من الأبعد للأقرب، ملونة حسب الضوء.
pub fn solid_faces(s: &Solid, frame: f32) -> Vec<(u32, Vec<P>)> {
    let k = at_keys(&s.keys, frame).unwrap_or([0.0; 3]);
    let ((sy, cy), (sp, cp)) = (k[1].to_radians().sin_cos(), k[2].to_radians().sin_cos());
    let v: Vec<[f32; 3]> = s.verts.iter().map(|v| { let (x, z) = (v[0] * cy + v[2] * sy, v[2] * cy - v[0] * sy); [x, v[1] * cp - z * sp, v[1] * sp + z * cp] }).collect();
    let put = |p: [f32; 3]| { let d = 4.0 / (4.0 - p[2]).max(0.5); (s.x + p[0] * d * s.size / 2.0, s.y - p[1] * d * s.size / 2.0) };
    let mut out: Vec<(f32, u32, Vec<P>)> = s.faces.iter().filter_map(|(f, c)| {
        let g = |i: usize| v[f[i] as usize];
        let (a, b, d) = (g(0), g(1), g(2));
        let (u, w) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [d[0] - a[0], d[1] - a[1], d[2] - a[2]]);
        let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt(); if l < 1e-9 { return None; }
        let pts: Vec<P> = f.iter().map(|i| put(v[*i as usize])).collect();
        let area: f32 = (0..pts.len()).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % pts.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
        if area >= 0.0 { return None; } // ظهر الوجه
        let light = (n[0] * -0.35 + n[1] * 0.6 + n[2] * 0.72) / l;
        let q = 0.55 + 0.45 * light.max(0.0);
        let col = (0..3).fold(*c & 0xFF000000, |o, i| o | ((((*c >> (i * 8)) & 255) as f32 * q) as u32) << (i * 8));
        Some((f.iter().map(|i| v[*i as usize][2]).sum::<f32>() / f.len() as f32, col, pts))
    }).collect();
    out.sort_by(|a, b| a.0.fcmp(&b.0));
    out.into_iter().map(|x| (x.1, x.2)).collect()
}
