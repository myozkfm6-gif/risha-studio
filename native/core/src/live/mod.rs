//! رسم حي: صورة شخصية كارتونية ← طبقات vector مرتبة ← شخصية جاهزة للعظام.
//! هندسة صور بس، على الجهاز: ماكو نموذج توليدي ولا نت. المراحل:
//! حواف وتدرج محلي (gradient) ← مناطق لونية (مكونات متصلة ونمو مناطق) ← تغطية الحبر ← تنحيف (skeleton) ← ملائمة منحنيات ← فهم الأجزاء ← مفاصل ← مقارنة.
pub mod ink;
pub mod parts;
pub mod rig;
pub mod build;
pub mod compare;
pub mod segment;
pub mod shape;

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

pub type P = (f32, f32);

/// تقدم التحليل والتحكم بيه من الواجهة. وحدة وحدة بالمرة تكفي (الشاشة وحدة).
pub struct Job { stage: AtomicU32, part: AtomicU32, order: AtomicU32 }
pub static JOB: Job = Job { stage: AtomicU32::new(0), part: AtomicU32::new(0), order: AtomicU32::new(0) };
/// مراحل العمل بترتيبها (الواجهة تترجمها).
pub const STAGES: [&str; 8] = ["read", "regions", "ink", "lines", "shapes", "parts", "joints", "compare"];

impl Job {
    pub fn start(&self) { self.stage.store(0, Relaxed); self.part.store(0, Relaxed); self.order.store(0, Relaxed); }
    /// 0 كمّل، 1 وگّف مؤقت، 2 ألغِ.
    pub fn order(&self, o: u32) { self.order.store(o, Relaxed); }
    /// (المرحلة، نسبتها بالألف).
    pub fn now(&self) -> (u32, u32) { (self.stage.load(Relaxed), self.part.load(Relaxed)) }
    pub fn at(&self, stage: u32, part: f32) -> Result<(), String> {
        self.stage.store(stage, Relaxed); self.part.store((part.clamp(0.0, 1.0) * 1000.0) as u32, Relaxed);
        while self.order.load(Relaxed) == 1 { std::thread::sleep(std::time::Duration::from_millis(40)); }
        if self.order.load(Relaxed) == 2 { return Err("cancelled".into()); }
        Ok(())
    }
}

/// إعدادات الدقة. تنحفظ بالمشروع وبالتطبيق حتى تنعاد على صورة ثانية.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct Opt {
    /// حجم الشغل: جذر مساحة الصورة (بكسل).
    pub size: u32,
    /// فرق اللون الي يفصل منطقتين (ΔE).
    pub color: f32,
    /// حساسية الخطوط: 0..1 (أعلى = يلگي خطوط أبهت).
    pub lines: f32,
    /// أصغر منطقة تبقى (بكسل مربع لكل مليون بكسل).
    pub speck: f32,
    /// نعومة المنحنيات: 0..1.
    pub smooth: f32,
    /// يفصل الأجزاء الي بيناتها خط مفتوح (كم وصدر).
    pub split: bool,
}
impl Default for Opt { fn default() -> Opt { Opt { size: 1600, color: 4.0, lines: 0.6, speck: 10.0, smooth: 0.5, split: true } } }
impl Opt {
    pub fn safe(&self) -> Opt {
        let f = |v: f32, d: f32, a: f32, b: f32| if v.is_finite() { v.clamp(a, b) } else { d };
        Opt { size: self.size.clamp(400, 4096), color: f(self.color, 4.0, 1.5, 12.0), lines: f(self.lines, 0.6, 0.0, 1.0), speck: f(self.speck, 10.0, 0.0, 400.0), smooth: f(self.smooth, 0.5, 0.0, 1.0), split: self.split }
    }
}

/// صورة العمل: ألوان Lab وشفافية، بحجم العمل.
pub struct Work { pub w: usize, pub h: usize, pub lab: Vec<[f32; 3]>, pub alpha: Vec<u8>, /// بكسل العمل لكل بكسل أصلي
    pub k: f32, pub clear: bool }

pub fn lab(c: [f32; 3]) -> [f32; 3] {
    let f = |v: f32| { let v = v / 255.0; if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let (r, g, b) = (f(c[0]), f(c[1]), f(c[2]));
    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047; let y = 0.2126729 * r + 0.7151522 * g + 0.072175 * b; let z = (0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883;
    let q = |t: f32| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (x, y, z) = (q(x), q(y), q(z)); [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}
pub fn rgb(l: [f32; 3]) -> [f32; 3] {
    let fy = (l[0] + 16.0) / 116.0; let fx = fy + l[1] / 500.0; let fz = fy - l[2] / 200.0;
    let q = |t: f32| if t * t * t > 0.008856 { t * t * t } else { (t - 16.0 / 116.0) / 7.787 };
    let (x, y, z) = (q(fx) * 0.95047, q(fy), q(fz) * 1.08883);
    let g = |v: f32| { let v = v.clamp(0.0, 1.0); 255.0 * if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } };
    [g(3.2404542 * x - 1.5371385 * y - 0.4985314 * z), g(-0.969266 * x + 1.8760108 * y + 0.041556 * z), g(0.0556434 * x - 0.2040259 * y + 1.0572252 * z)]
}
pub fn argb(l: [f32; 3]) -> u32 { let c = rgb(l).map(|v| v.round().clamp(0.0, 255.0) as u32); 0xFF000000 | c[0] << 16 | c[1] << 8 | c[2] }
pub fn de(a: &[f32; 3], b: &[f32; 3]) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }

/// يجهز صورة العمل: تصغير بمتوسط المساحة، أو تكبير ناعم للصور الصغيرة (الخط الرفيع ينقاس أدق).
pub fn work(img: &crate::raster::Rgba, o: &Opt) -> Work {
    let (iw, ih) = (img.w as usize, img.h as usize); let mid = (iw as f32 * ih as f32).sqrt();
    let k = (o.size as f32 / mid).min(if mid < 500.0 { 3.0 } else { 2.0 }); let k = if k > 1.0 && k < 1.35 || k < 1.0 && k > 0.93 { 1.0 } else { k };
    let (w, h) = (((iw as f32 * k).round() as usize).max(8), ((ih as f32 * k).round() as usize).max(8));
    let clear = img.px.chunks_exact(4).step_by(7).filter(|p| p[3] < 40).count() * 7 > iw * ih / 200;
    let at = |x: usize, y: usize| { let i = (y.min(ih - 1) * iw + x.min(iw - 1)) * 4; let a = img.px[i + 3] as f32 / 255.0; [img.px[i] as f32 * a + 255.0 * (1.0 - a), img.px[i + 1] as f32 * a + 255.0 * (1.0 - a), img.px[i + 2] as f32 * a + 255.0 * (1.0 - a), a * 255.0] };
    let mut out = vec![[0.0f32; 3]; w * h]; let mut alpha = vec![255u8; w * h];
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 6); let rows = h.div_ceil(n);
    std::thread::scope(|s| { for (c, (o, al)) in out.chunks_mut(rows * w).zip(alpha.chunks_mut(rows * w)).enumerate() { let at = &at; s.spawn(move || {
        for (i, (o, al)) in o.iter_mut().zip(al).enumerate() { let (x, y) = (i % w, c * rows + i / w); let mut v = [0.0f32; 4];
            if k < 1.0 { let (x0, x1, y0, y1) = (x as f32 / k, (x + 1) as f32 / k, y as f32 / k, (y + 1) as f32 / k); let mut t = 0.0;
                for yy in y0 as usize..(y1.ceil() as usize).min(ih) { let fy = (y1.min(yy as f32 + 1.0) - y0.max(yy as f32)).max(0.0); for xx in x0 as usize..(x1.ceil() as usize).min(iw) { let f = fy * (x1.min(xx as f32 + 1.0) - x0.max(xx as f32)).max(0.0); let p = at(xx, yy); for q in 0..4 { v[q] += p[q] * f; } t += f; } }
                for q in v.iter_mut() { *q /= t.max(1e-6); }
            } else if k == 1.0 { v = at(x, y); } else { let (sx, sy) = (((x as f32 + 0.5) / k - 0.5).max(0.0), ((y as f32 + 0.5) / k - 0.5).max(0.0)); let (a, b) = (sx as usize, sy as usize); let (fx, fy) = (sx - a as f32, sy - b as f32);
                let (p, q, r, s) = (at(a, b), at(a + 1, b), at(a, b + 1), at(a + 1, b + 1)); for c in 0..4 { v[c] = (p[c] * (1.0 - fx) + q[c] * fx) * (1.0 - fy) + (r[c] * (1.0 - fx) + s[c] * fx) * fy; } }
            *o = lab([v[0], v[1], v[2]]); *al = v[3] as u8; }
    }); } });
    Work { w, h, lab: out, alpha, k, clear }
}

/// مستطيل الشخصية إذا كانت أقل من نص الصورة بوضوح وحواليها لون واحد.
fn focus(img: crate::raster::Rgba) -> (crate::raster::Rgba, Option<[u32; 4]>) {
    let (w, h) = (img.w as usize, img.h as usize); let at = |x: usize, y: usize| { let p = &img.px[(y * w + x) * 4..]; let a = p[3] as f32 / 255.0; [0, 1, 2].map(|c| p[c] as f32 * a + 255.0 * (1.0 - a)) };
    let edge: Vec<[f32; 3]> = (0..w).flat_map(|x| [at(x, 0), at(x, h - 1)]).chain((0..h).flat_map(|y| [at(0, y), at(w - 1, y)])).collect(); let bg = [0, 1, 2].map(|c| { let mut v: Vec<f32> = edge.iter().map(|p| p[c]).collect(); v.sort_by(f32::total_cmp); v[v.len() / 2] });
    let far = |p: &[f32; 3]| (0..3).map(|c| (p[c] - bg[c]).abs()).fold(0.0f32, f32::max) > 18.0; if edge.iter().filter(|p| far(p)).count() * 50 > edge.len() { return (img, None); }
    let mut b = [w, h, 0, 0]; for y in 0..h { for x in 0..w { if far(&at(x, y)) { b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)]; } } } if b[2] <= b[0] || b[3] <= b[1] { return (img, None); }
    let pad = ((b[2] - b[0]).max(b[3] - b[1]) / 12).max(6); let c = [b[0].saturating_sub(pad), b[1].saturating_sub(pad), (b[2] + pad).min(w), (b[3] + pad).min(h)]; let (cw, ch) = (c[2] - c[0], c[3] - c[1]); if cw * ch * 100 > w * h * 45 || cw < 24 || ch < 24 { return (img, None); }
    let mut px = Vec::with_capacity(cw * ch * 4); for y in c[1]..c[3] { px.extend_from_slice(&img.px[(y * w + c[0]) * 4..(y * w + c[2]) * 4]); } (crate::raster::Rgba { w: cw as _, h: ch as _, px }, Some(c.map(|v| v as u32)))
}

/// صورة (PNG/JPG/WebP) ← مشروع ريشة كامل. التقرير بـ meta "live_draw".
pub fn run(name: &str, bytes: &[u8], o: &Opt) -> Result<crate::import::Imported, String> {
    let o = o.safe(); let t0 = std::time::Instant::now(); JOB.at(0, 0.0)?;
    let img = crate::import::raster::decode_any(bytes)?; if img.w < 24 || img.h < 24 { return Err("small".into()); }
    // شخصية صغيرة بخلفية سادة واسعة: نركز على مكانها حتى تاخذ الدقة كلها
    let whole = (img.w, img.h); let (img, cut) = focus(img); let cropped; let bytes: &[u8] = if cut.is_some() { cropped = crate::raster::encode_png(&img); &cropped } else { bytes };
    let m = work(&img, &o); JOB.at(1, 0.0)?;
    let mut s = segment::segment(&m, &o)?; let t1 = t0.elapsed();
    let i = ink::extract(&m, &s, &o)?; let t2 = t0.elapsed(); let (nl, nb, nd, wide) = (i.lines.len(), i.blobs.len(), i.dots.len(), i.width);
    JOB.at(5, 0.0)?; let mut f = parts::understand(&m, &mut s, i, &o);
    let mut note = serde_json::json!({"size": [whole.0, whole.1], "focus": cut, "work": [m.w, m.h], "regions": s.regions.len(), "lines": nl, "blobs": nb, "dots": nd, "line_width": wide / m.k, "options": o});
    // أول رسمة نقارنها بالأصل، والي ناقص بوضوح ينضاف كتصحيح بلونه الحقيقي بجزئه
    let first = build::make(&m, &s, &f, &o, &img, name, bytes, &mut note)?; let fixed = build::repair(&m, &s, &mut f, &build::render(&first.doc, &m), &o); drop(first); note["patches"] = serde_json::json!(fixed);
    let mut out = build::make(&m, &s, &f, &o, &img, name, bytes, &mut note)?; let t3 = t0.elapsed();
    JOB.at(7, 0.0)?; let r = build::render(&out.doc, &m); let sc = compare::score(&m.lab, &r, m.w, m.h, f.bg);
    note["score"] = serde_json::json!(sc); note["face"] = serde_json::json!(f.face); note["parts"] = serde_json::json!(f.parts.iter().map(|p| serde_json::json!({"key": p.key, "name": p.name, "shapes": p.regions.len() + p.blobs.len() + p.fills.len() + p.patches.len(), "lines": p.lines.len(), "dots": p.dots.len()})).collect::<Vec<_>>()); note["layers"] = serde_json::json!(out.doc.layers.len() - 1); note["ms"] = serde_json::json!([t1.as_millis() as u64, t2.as_millis() as u64, t3.as_millis() as u64, t0.elapsed().as_millis() as u64]);
    out.doc.meta.insert("live_draw".into(), note.to_string()); JOB.at(7, 1.0)?;
    let mut im = crate::import::Imported::new("رسم حي", name, out.doc.width, out.doc.height, 24, 96); im.doc = out.doc; im.assets = out.assets; Ok(im)
}
