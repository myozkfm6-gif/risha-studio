//! Moho / Anime Studio (‎.moho‎ = zip بداخله Project.mohoproj بصيغة JSON، و‎.mohoproj‎ مباشرة).
//!
//! نقرا المشروع بعناصره الأصلية:
//! - طبقات الرسم (MeshLayer): النقاط والمنحنيات (بيزيه بنعومة كل نقطة)، والأشكال المملوءة الي تتجمع
//!   من قطع منحنيات مختلفة، والخطوط بلونها وسمكها وترتيب رسمها.
//! - العظام (BoneLayer): الشجرة كاملة بأطوالها وزواياها، وكل نقطة مربوطة بعظمتها مثل موهو
//!   (والقطعة بين نقطتين على عظمتين تنمزج بالتدريج)، والطبقة المربوطة بعظمة كلها تتبعها.
//! - حركة العظام على الخط الزمني (الموضع والزاوية والحجم) بمفاتيحها.
//! - طبقات التبديل (SwitchLayer): كل خيار طبقة، والظاهر يتبدل بمفاتيح الشفافية حسب الوقت.
//! - المجاميع تبقى مجاميع (مجلدات طبقات).
//! - العظام الذكية: وقت كل حركة يتحدد من زاوية عظمتها، وأثرها على العظام والظهور والتبديل ينخبز.
//! ما نقراه (ونگول بصراحة): تشويه النقاط داخل الحركات الذكية وحركات النقاط نفسها، الفيزياء، الصور والأصوات الخارجية، والأفعال (Actions).
//! الإحداثيات: وحدة موهو = نص ارتفاع الشاشة، و y لفوگ؛ نحولها لبكسل و y لجوه.
use crate::geom::Fcmp;
use super::{key, stroke, Imported};
use crate::model::*;
use serde_json::Value;
use std::collections::HashMap;

/// قيمة قناة موهو بالإطار صفر (وضع الراحة).
fn v0(v: &Value) -> &Value {
    if let Some(a) = v.get("val").and_then(|a| a.as_array()) {
        if let Some(f) = a.first() { return f; }
    }
    v
}
thread_local! {
    /// إطارات بالثانية للمشروع الي ينستورد (مقابض بيزيه بموهو محسوبة بالثواني).
    static FPS: std::cell::Cell<f64> = const { std::cell::Cell::new(24.0) };
    /// حالة عظمة ذكية نحسب عندها الشكل (اسم الحركة، الوقت): كل قراءة قناة تضيف فرق الحركة.
    static ACT: std::cell::RefCell<Option<(String, f64)>> = const { std::cell::RefCell::new(None) };
    /// وقت على الخط الزمني (إطار موهو) نقرا عنده مواضع النقاط المتحركة (تحريك النقاط).
    static TIME: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}
fn with_time<R>(t: f64, f: impl FnOnce() -> R) -> R {
    TIME.with(|x| x.set(Some(t)));
    let r = f();
    TIME.with(|x| x.set(None));
    r
}
/// القناة بيها أكثر من مفتاح على الخط الزمني (مو بس بالحركات).
fn animated(ch: &Value) -> bool { ch.get("when").and_then(|w| w.as_array()).map_or(false, |w| w.len() > 1) }
fn act_delta(ch: &Value) -> Option<Vec<f64>> {
    ACT.with(|a| {
        let a = a.borrow();
        let (n, t) = a.as_ref()?;
        let p = action(ch, n)?;
        let (now, zero) = (sample(p, *t), sample(p, 0.0));
        Some(now.iter().zip(zero.iter().chain(std::iter::repeat(&0.0))).map(|(a, b)| a - b).collect())
    })
}
fn with_act<R>(an: &str, t: f64, f: impl FnOnce() -> R) -> R {
    ACT.with(|a| *a.borrow_mut() = Some((an.to_string(), t)));
    let r = f();
    ACT.with(|a| *a.borrow_mut() = None);
    r
}
/// قناة نعم/لا (قلب الطبقة)، والعظمة الذكية تكدر تبدلها.
fn yes(v: Option<&Value>) -> bool {
    let Some(ch) = v else { return false };
    if let Some((n, t)) = ACT.with(|a| a.borrow().clone()) { if let Some(p) = action(ch, &n) { return flip_at(Some(p), t); } }
    v0(ch).as_bool().unwrap_or(false)
}
fn f0(v: Option<&Value>, d: f64) -> f64 {
    let Some(ch) = v else { return d };
    let x = v0(ch).as_f64().unwrap_or(d);
    x + act_delta(ch).and_then(|v| v.first().copied()).unwrap_or(0.0)
}
fn xy0(v: Option<&Value>) -> (f64, f64) {
    let Some(ch) = v else { return (0.0, 0.0) };
    let p = v0(ch);
    let (x, y) = match TIME.with(|t| t.get()) {
        Some(t) if animated(ch) => { let s = sample(ch, t); (s.first().copied().unwrap_or(0.0), s.get(1).copied().unwrap_or(0.0)) }
        _ => (p.get("x").and_then(|x| x.as_f64()).unwrap_or(0.0), p.get("y").and_then(|x| x.as_f64()).unwrap_or(0.0)),
    };
    match act_delta(ch) { Some(d) if d.len() >= 2 => (x + d[0], y + d[1]), _ => (x, y) }
}
fn color(v: Option<&Value>) -> Option<[f32; 4]> {
    let c = v.map(v0)?;
    let g = |k: &str| c.get(k).and_then(|x| x.as_f64()).map(|x| x as f32);
    let mut o = [g("r")?, g("g")?, g("b")?, g("a").unwrap_or(1.0)];
    if let Some((n, t)) = ACT.with(|a| a.borrow().clone()) {
        if let Some(a) = v.and_then(|v| action(v, &n)).and_then(|p| color_at(p, t)) { o = a; }
    }
    Some(o)
}
fn argb(c: [f32; 4]) -> u32 { super::argb(c[0], c[1], c[2], c[3]) }

/// لون قناة لون بوقت معيّن (المفاتيح r/g/b/a، مزج خطي بينها).
fn color_at(ch: &Value, t: f64) -> Option<[f32; 4]> {
    let (w, v) = (ch.get("when")?.as_array()?, ch.get("val")?.as_array()?);
    let at = |i: usize| -> Option<[f32; 4]> { let g = |k: &str| v.get(i)?.get(k)?.as_f64().map(|x| x as f32); Some([g("r")?, g("g")?, g("b")?, g("a").unwrap_or(1.0)]) };
    let tm = |i: usize| w[i].as_f64().unwrap_or(0.0);
    let i = (0..w.len()).rev().find(|&i| tm(i) <= t).unwrap_or(0);
    let a = at(i)?;
    if i + 1 >= w.len() || t <= tm(i) { return Some(a); }
    let (b, u) = (at(i + 1)?, ((t - tm(i)) / (tm(i + 1) - tm(i)).max(1e-6)) as f32);
    Some(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * u))
}

/// تحويل مستوي بوحدات موهو: x' = a x + c y + e ، y' = b x + d y + f
#[derive(Clone, Copy)]
struct Aff([f64; 6]);
impl Aff {
    const ID: Aff = Aff([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    fn mul(&self, o: &Aff) -> Aff {
        let (a, b) = (self.0, o.0);
        Aff([a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3],
            a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]])
    }
    fn apply(&self, x: f64, y: f64) -> (f64, f64) { let m = self.0; (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]) }
    fn inv(&self) -> Aff {
        let m = self.0;
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-12 { return Aff::ID; }
        let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
        Aff([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])])
    }
    /// تحويل الطبقة وقت الراحة (بدون حركة الخط الزمني؛ حركتها تنضاف كمسار حركة للطبقة).
    fn of_layer(l: &Value) -> Aff {
        let saved = TIME.with(|x| x.replace(None));
        let r = Aff::of_layer_raw(l);
        TIME.with(|x| x.set(saved));
        r
    }
    /// تحويل الطبقة بإطار موهو t.
    fn of_layer_at(l: &Value, t: f64) -> Aff { with_time(t, || Aff::of_layer_raw(l)) }
    /// تحويل طبقة موهو: إزاحة، ثم حول نقطة الأصل: دوران وحجم وقلب.
    fn of_layer_raw(l: &Value) -> Aff {
        let tr = l.get("transforms");
        let (tx, ty) = tr.and_then(|t| t.get("translation")).map(|v| xy0(Some(v))).unwrap_or((0.0, 0.0));
        let (mut sx, mut sy) = tr.and_then(|t| t.get("scale")).map(|v| xy0(Some(v))).filter(|s| s.0 != 0.0 || s.1 != 0.0).unwrap_or((1.0, 1.0));
        if yes(tr.and_then(|t| t.get("flip_h"))) { sx = -sx; }
        if yes(tr.and_then(|t| t.get("flip_v"))) { sy = -sy; }
        let rz = match (tr.and_then(|t| t.get("rotation_z")), TIME.with(|x| x.get())) {
            (Some(ch), Some(t)) if animated(ch) => sample(ch, t).first().copied().unwrap_or(0.0),
            (ch, _) => f0(ch, 0.0),
        };
        let (ox, oy) = xy0(l.get("origin"));
        let (s, c) = rz.sin_cos();
        let m = Aff([c * sx, s * sx, -s * sy, c * sy, 0.0, 0.0]);
        let o = Aff([1.0, 0.0, 0.0, 1.0, ox + tx, oy + ty]).mul(&m).mul(&Aff([1.0, 0.0, 0.0, 1.0, -ox, -oy]));
        o
    }
}

/// مكونات قيمة: رقم، أو x,y، أو صح/خطأ.
fn comp(v: &Value) -> Vec<f64> {
    if let Some(n) = v.as_f64() { return vec![n]; }
    if let Some(b) = v.as_bool() { return vec![if b { 1.0 } else { 0.0 }]; }
    if v.is_object() {
        return ["x", "y", "z"].iter().filter_map(|k| v.get(*k).and_then(|x| x.as_f64())).collect();
    }
    vec![]
}
/// قيمة القناة بإطار معيّن (خطي بين المفاتيح، وثابت للنصوص والصح/خطأ).
pub(super) fn sample(ch: &Value, f: f64) -> Vec<f64> {
    let (Some(w), Some(v)) = (ch.get("when").and_then(|a| a.as_array()), ch.get("val").and_then(|a| a.as_array())) else { return comp(ch) };
    if v.is_empty() { return vec![]; }
    let step = matches!(ch.get("type").and_then(|t| t.as_str()), Some("Bool") | Some("String") | Some("Int"));
    let t: Vec<f64> = w.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
    let Some(i) = (0..t.len().min(v.len())).rev().find(|&i| t[i] <= f) else { return comp(&v[0]) };
    // مفتاح «دورة» بموهو (im=5): بعده الحركة ترجع تعيد من إطار سابق لحد ما يجي المفتاح الجاي
    if f > t[i] {
        if let Some(cy) = ch.get("interp").and_then(|a| a.get(i)).filter(|o| o.get("im").and_then(|m| m.as_i64()) == Some(5)) {
            let v1 = cy.get("v1").and_then(|x| x.as_f64()).unwrap_or(-1.0);
            let v2 = cy.get("v2").and_then(|x| x.as_f64()).unwrap_or(-1.0);
            let back = if v1 >= 0.0 { v1 } else { v2 };
            let period = t[i] - back;
            if back >= 0.0 && period >= 1.0 {
                let g = back + (f - t[i]).rem_euclid(period);
                if g < t[i] { return sample(ch, g); }
            }
        }
    }
    if step || i + 1 >= t.len().min(v.len()) || t[i] == f { return comp(&v[i]); }
    // أنواع المفاتيح بموهو (نفس جدول موهو): 0 خطي، 1 ناعم، 2 تسهيل، 3 ثابت، 4 ضوضاء، 5 دورة، 6 وضعية،
    // 7 تسهيل دخول، 8 تسهيل خروج، 9 بيزيه، 10 مطاطي، 11 ارتداد
    let key = ch.get("interp").and_then(|a| a.get(i));
    let im = key.and_then(|o| o.get("im")).and_then(|m| m.as_i64()).unwrap_or(0);
    if im == 3 || im == 6 { return comp(&v[i]); }
    let dt = t[i + 1] - t[i];
    let u = (f - t[i]) / dt;
    let (a, b) = (comp(&v[i]), comp(&v[i + 1]));
    match im {
        // ناعم: منحنى يمر بالمفاتيح وميله من الجيران (مثل موهو)، والطرفين يبدون/يخلصون هادئ
        1 => {
            let n = t.len().min(v.len());
            let slope = |j: usize| -> Vec<f64> {
                if j == 0 || j + 1 >= n { return vec![0.0; a.len()]; }
                let (p, q) = (comp(&v[j - 1]), comp(&v[j + 1]));
                p.iter().zip(q).map(|(p, q)| (q - p) / (t[j + 1] - t[j - 1])).collect()
            };
            let (m0, m1) = (slope(i), slope(i + 1));
            let (u2, u3) = (u * u, u * u * u);
            let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
            a.iter().zip(&b).enumerate().map(|(k, (p, q))| {
                h00 * p + h10 * dt * m0.get(k).copied().unwrap_or(0.0) + h01 * q + h11 * dt * m1.get(k).copied().unwrap_or(0.0)
            }).collect()
        }
        // بيزيه: مقابض بزاوية ونسبة من المدة لكل مكوّن (ao/po خروج، ai/pi دخول)
        9 => {
            let bz = key.and_then(|k| k.get("b")).and_then(|b| b.as_array());
            let fps = FPS.with(|x| x.get());
            a.iter().zip(&b).enumerate().map(|(k, (p, q))| {
                let h = bz.and_then(|b| b.get(k).or(b.first()));
                let g = |n: &str, d: f64| h.and_then(|h| h.get(n)).and_then(|x| x.as_f64()).unwrap_or(d);
                let (po, pi) = (g("po", 1.0 / 3.0).clamp(0.0, 1.0), g("pi", 1.0 / 3.0).clamp(0.0, 1.0));
                let ls = dt / fps;
                let (y1, y2) = (p - po * ls * g("ao", 0.0).tan(), q + pi * ls * g("ai", 0.0).tan());
                let (x1, x2) = (po, 1.0 - pi);
                // نلگه s الي يخلي الوقت = u (المنحنى بالوقت يتزايد)، وبعدين القيمة
                let (mut lo, mut hi) = (0.0f64, 1.0f64);
                for _ in 0..30 {
                    let s = (lo + hi) / 2.0; let r = 1.0 - s;
                    let x = 3.0 * r * r * s * x1 + 3.0 * r * s * s * x2 + s * s * s;
                    if x < u { lo = s } else { hi = s }
                }
                let s = (lo + hi) / 2.0; let r = 1.0 - s;
                r * r * r * p + 3.0 * r * r * s * y1 + 3.0 * r * s * s * y2 + s * s * s * q
            }).collect()
        }
        _ => {
            let w = match im {
                2 => u * u * (3.0 - 2.0 * u),
                7 => u * u,
                8 => 1.0 - (1.0 - u) * (1.0 - u),
                _ => u,
            };
            a.iter().zip(&b).map(|(p, q)| p + (q - p) * w).collect()
        }
    }
}
fn sample_str(ch: &Value, f: f64) -> String {
    let (Some(w), Some(v)) = (ch.get("when").and_then(|a| a.as_array()), ch.get("val").and_then(|a| a.as_array())) else { return v0(ch).as_str().unwrap_or("").into() };
    let i = (0..w.len().min(v.len())).rev().find(|&i| w[i].as_f64().unwrap_or(0.0) <= f).unwrap_or(0);
    let ti = w.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
    if f > ti {
        if let Some(cy) = ch.get("interp").and_then(|a| a.get(i)).filter(|o| o.get("im").and_then(|m| m.as_i64()) == Some(5)) {
            let v1 = cy.get("v1").and_then(|x| x.as_f64()).unwrap_or(-1.0);
            let back = if v1 >= 0.0 { v1 } else { cy.get("v2").and_then(|x| x.as_f64()).unwrap_or(-1.0) };
            let period = ti - back;
            if back >= 0.0 && period >= 1.0 { let g = back + (f - ti).rem_euclid(period); if g < ti { return sample_str(ch, g); } }
        }
    }
    v.get(i).and_then(|x| x.as_str()).unwrap_or("").into()
}
/// منحنى حركة ذكية معيّنة داخل قناة.
fn action<'a>(ch: &'a Value, name: &str) -> Option<&'a Value> {
    ch.get("actions")?.as_array()?.iter().find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name))?.get("pose").filter(|p| p.is_object())
}

struct Ctx<'a> {
    im: &'a mut Imported,
    k: f32,
    cx: f32,
    cy: f32,
    /// عظام كل طبقة عظام: فهرس موهو → معرّف ريشة.
    bones: Vec<Id>,
    /// تحويل طبقات العظام الأب (موهو يحجّم ويزيح طبقة العظام كلها؛ مثل الورقة المصغرة لـ0.14).
    root: Aff,
    /// كم طبقة عظام إحنا جوّاها؛ برّا طبقة العظام الأشكال ما تنربط بالعظام (مثل موهو).
    in_bones: usize,
    /// بداية عظام طبقة العظام الحالية بـ`bones` وعددها (أرقام النقاط بموهو محلية لكل هيكل).
    bbase: usize,
    bcount: usize,
    /// العظام الي تأثر على كل طبقة (flexi_bone_subset) حسب uuid الطبقة، ومنحني التشويه لكل طبقة.
    flexi: HashMap<String, Vec<usize>>,
    /// موضع العظام بالعالم وقت الراحة (للربط بالأقرب).
    bone_seg: Vec<((f32, f32), (f32, f32))>,
    /// قوة كل عظمة بموهو: العظمة بقوة 0 ما تسحب النقاط القريبة منها (بس النقاط المربوطة بيها صراحة)
    bone_str: Vec<f32>,
    /// خريطة كل هيكل لملف موهو الأصلي (للتصدير الراجع بالعظام).
    rigs: Vec<Value>,
    frame_of: i64,
    frames: u32,
    /// العظام الذكية: اسم الحركة ورقمها بـ doc.smart_bones.
    smart: Vec<(String, usize)>,
    curves: usize,
    shapes: usize,
    /// رسومات إضافية من حركة النقاط.
    cells: usize,
    /// قناع المجموعة الحالية: شغّال؟ وأي طبقة هي القناع الحالي.
    mask_on: bool,
    /// أقنعة المجموعة الحالية: مجموعة (الأول معبّى) ومطروحة
    mask: Vec<Id>,
    mask_sub: Vec<Id>,
    /// داخل مجموعة عادية: وضع القناع مال المجموعة هو الي يمشي على أولادها
    mask_mode: Option<i64>,
    masks: usize,
    /// قرار كل ثقب (ضربة الأساس، نقطة الجسر، نقطة الفتحة، عكس) يتثبّت من وضع الراحة حتى تبقى ترتيب النقاط نفسها بكل حالات العظام الذكية
    holes: HashMap<(usize, i64, usize), (usize, usize, usize, bool)>,
    /// ضربات أشكال «التقاطع» (combo 3): تنرسم بس جوّا الأشكال الي تحتها بنفس الطبقة (مثل البؤبؤ جوّا العين).
    inter: std::collections::HashSet<Id>,
    switches: usize,
    dynamics: usize,
    controls: usize,
    targets: Vec<Id>,
    /// حركة الطبقات على الخط الزمني (إزاحة/دوران/حجم طبقة موهو وآبائها) لكل طبقة ريشة، بالبكسل، لكل إطار.
    lmove: HashMap<Id, Vec<Aff>>,
    /// طبقة ريشة لكل طبقة رسم بموهو (uuid)، والرقع (PatchLayer): طبقة الرقعة ← uuid الطبقة الهدف.
    by_uuid: HashMap<String, Id>,
    patches: Vec<(Id, String)>,
    /// ملفات الحزمة (zip) حتى نلگه الصور والأصوات الي يشير إلها المشروع.
    files: &'a HashMap<String, Vec<u8>>,
    /// صور وأصوات انستوردت / ما انلگت.
    media: (usize, usize, Vec<String>),
}

/// إذا الطبقة تتحرك على الخط الزمني (إزاحة أو دوران أو حجم)، نسجّل فرق حركتها لكل إطار على طبقات ريشة الي جوّاها.
/// parent: تحويل آبائها بوحدات موهو (وقت الراحة).
fn record_motion(c: &mut Ctx, l: &Value, parent: Aff, ids: &[Id]) {
    let Some(tr) = l.get("transforms") else { return };
    if !["translation", "scale", "rotation_z"].iter().any(|k| tr.get(*k).map_or(false, animated)) || ids.is_empty() { return; }
    let k = c.k as f64;
    let s = Aff([k, 0.0, 0.0, -k, c.cx as f64, c.cy as f64]);
    let w = s.mul(&parent);
    let (wi, rest_inv) = (w.inv(), Aff::of_layer(l).inv());
    for r in 0..c.frames as usize {
        let d = w.mul(&Aff::of_layer_at(l, (c.frame_of + r as i64) as f64)).mul(&rest_inv).mul(&wi);
        for id in ids {
            let v = c.lmove.entry(*id).or_insert_with(|| vec![Aff::ID; c.frames as usize]);
            v[r] = d.mul(&v[r]);
        }
    }
}

/// نصف قطر رقعة موهو قبل حجمها (وحدات موهو؛ معايَر على صور موهو المحفوظة داخل الملفات).
const PATCH_R: f64 = 0.5;

/// يرتب تحكم العظام حتى المصدر ينحسب قبل الي يتبعه (سلسلة: أ يتبع ب، وب يتبع ج).
fn order_controls(doc: &mut Document) {
    use crate::fx::Fx;
    let link = |f: &Fx| match f { Fx::CopyRot { bone, source, .. } | Fx::Driver { bone, source, .. } => Some((*bone, *source)), _ => None };
    let mut up: HashMap<Id, Vec<Id>> = HashMap::new();
    for (b, s) in doc.fx.iter().filter_map(link) { up.entry(b).or_default().push(s); }
    fn depth(b: Id, up: &HashMap<Id, Vec<Id>>, left: usize) -> usize {
        if left == 0 { return 0; }
        up.get(&b).map_or(0, |v| 1 + v.iter().map(|s| depth(*s, up, left - 1)).max().unwrap_or(0))
    }
    let slots: Vec<usize> = (0..doc.fx.len()).filter(|&i| link(&doc.fx[i]).is_some()).collect();
    let mut items: Vec<(usize, Fx)> = slots.iter().map(|&i| (depth(link(&doc.fx[i]).unwrap().0, &up, 12), doc.fx[i].clone())).collect();
    items.sort_by_key(|x| x.0);
    for (i, (_, f)) in slots.into_iter().zip(items) { doc.fx[i] = f; }
}

/// يدخل حلقة مسكّرة للداخل بمسافة d (باتجاه عمود كل نقطة).
fn inset(pts: &mut [Pt], d: f32) {
    let n = pts.len();
    if n < 3 || d <= 0.0 { return; }
    let o: Vec<(f32, f32)> = pts.iter().map(|p| (p.x, p.y)).collect();
    let sg = if signed_area(&o) > 0.0 { 1.0 } else { -1.0 };
    for i in 0..n {
        let far = |step: usize| (1..n).map(|k| o[(i + k * step) % n]).find(|q| (q.0 - o[i].0).hypot(q.1 - o[i].1) > 1e-3);
        let (Some(a), Some(b)) = (far(n - 1), far(1)) else { continue };
        let (tx, ty) = (b.0 - a.0, b.1 - a.1);
        let l = tx.hypot(ty);
        if l < 1e-4 { continue; }
        pts[i].x -= sg * ty / l * d;
        pts[i].y += sg * tx / l * d;
    }
}

/// يملّي كل رقعة بتعبئة طبقتها الهدف (بدون خطوط) بعد ما كل الطبقات انبنت.
fn fill_patches(c: &mut Ctx) {
    for (pid, uuid) in std::mem::take(&mut c.patches) {
        let src = c.by_uuid.get(&uuid).and_then(|t| c.im.doc.layer(*t)).cloned();
        let Some(src) = src else {
            // الهدف مو طبقة رسم (أو محذوف): نشيل الرقعة وقناعها
            let mask = c.im.doc.layer(pid).and_then(|l| l.clip);
            c.im.doc.layers.retain(|l| l.id != pid && Some(l.id) != mask);
            c.im.doc.tracks.retain(|t| t.target != Target::Layer(pid));
            for sb in c.im.doc.smart_bones.iter_mut() { for s in sb.samples.iter_mut() { s.vis.retain(|v| v.0 != pid); } }
            continue;
        };
        let mut map: HashMap<Id, Id> = HashMap::new();
        let mut cells = src.cells.clone();
        for cell in cells.iter_mut() {
            cell.strokes.retain(|s| s.fill.is_some());
            for s in cell.strokes.iter_mut() {
                let old = s.id;
                s.id = c.im.doc.alloc();
                map.entry(old).or_insert(s.id);
                // ندخل التعبئة نص سمك الخط حتى خط الطبقة الهدف يبقى بسمكه جوّا الدائرة
                inset(&mut s.points, s.width * 0.5);
                s.width = 0.0;
                s.color = s.fill.unwrap_or(s.color);
            }
        }
        // نفس تشوه العظام الذكية ونفس الظهور ونفس حركة الطبقة الهدف
        for sb in c.im.doc.smart_bones.iter_mut() {
            for smp in sb.samples.iter_mut() {
                let extra: Vec<_> = smp.points.iter().filter_map(|(id, d)| map.get(id).map(|n| (*n, d.clone()))).collect();
                smp.points.extend(extra);
                let vis: Vec<_> = smp.vis.iter().filter(|v| v.0 == src.id).map(|v| v.1).collect();
                if !smp.vis.iter().any(|v| v.0 == pid) { smp.vis.extend(vis.into_iter().map(|v| (pid, v))); }
            }
        }
        if let Some(m) = c.lmove.get(&src.id).cloned() { c.lmove.insert(pid, m); }
        let own = c.im.doc.tracks.iter().any(|t| t.target == Target::Layer(pid) && t.channel == Channel::Opacity);
        if !own {
            if let Some(mut t) = c.im.doc.tracks.iter().find(|t| t.target == Target::Layer(src.id) && t.channel == Channel::Opacity).cloned() {
                t.target = Target::Layer(pid);
                c.im.doc.tracks.push(t);
            }
        }
        for sw in c.im.doc.switches.iter_mut() {
            for o in sw.options.iter_mut() { if o.layers.contains(&src.id) && !o.layers.contains(&pid) { o.layers.push(pid); } }
        }
        if let Some(p) = c.im.doc.layers.iter_mut().find(|l| l.id == pid) {
            p.cells = cells;
            p.pivot = src.pivot;
            p.opacity = src.opacity;
            p.visible = src.visible;
        }
    }
}

/// يحوّل حركة الطبقات المسجّلة لمسارات (X/Y/دوران/حجم) لكل طبقة ريشة.
fn motion_tracks(c: &mut Ctx) {
    let mut all: Vec<(Id, Vec<Aff>)> = c.lmove.drain().collect();
    all.sort_by_key(|x| x.0);
    for (id, ds) in all {
        let piv = c.im.doc.layer(id).and_then(|l| l.pivot).unwrap_or([0.0, 0.0]);
        let (px, py) = (piv[0] as f64, piv[1] as f64);
        let mut ch: [Vec<Key>; 4] = Default::default();
        for (r, d) in ds.iter().enumerate() {
            let m = d.0;
            let rot = m[1].atan2(m[0]);
            let sc = (m[0] * m[0] + m[1] * m[1]).sqrt();
            // فرق الحركة = إزاحة(محور+م) · دوران · حجم · إزاحة(-محور)  →  م = ترجمة - محور + (دوران·حجم)·محور
            let (cs, sn) = (rot.cos() * sc, rot.sin() * sc);
            let mx = m[4] - px + (cs * px - sn * py);
            let my = m[5] - py + (sn * px + cs * py);
            for (i, v) in [mx, my, rot, sc].into_iter().enumerate() { ch[i].push(super::key(r as f32, v as f32, Interp::Linear)); }
        }
        let chans = [Channel::X, Channel::Y, Channel::Rot, Channel::Sx];
        let bases = [0.0, 0.0, 0.0, 1.0];
        let triv: Vec<bool> = (0..4).map(|i| ch[i].iter().all(|k| (k.value - bases[i]).abs() < 1e-4)).collect();
        if triv.iter().all(|t| *t) { continue; }
        for i in 0..4 {
            if i >= 2 && triv[i] { continue; }
            let vals: Vec<f32> = ch[i].iter().map(|k| k.value).collect();
            let keys = super::sparse_keys(&vals, if i < 2 { 0.02 } else { 0.0002 });
            c.im.doc.tracks.push(Track { target: Target::Layer(id), channel: chans[i], keys });
        }
    }
}

/// ملف من الحزمة بنفس الاسم (بدون مسار، بدون حالة الأحرف).
fn find_file<'f>(files: &'f HashMap<String, Vec<u8>>, path: &str) -> Option<&'f Vec<u8>> {
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
    if base.is_empty() { return None; }
    files.iter().find(|(k, _)| k.rsplit(['/', '\\']).next().unwrap_or(k).to_lowercase() == base).map(|(_, v)| v)
}

/// أول قيمة نصية بالطبقة تنتهي بامتداد من هاي (مسار الملف الخارجي).
fn file_ref(l: &Value, exts: &[&str]) -> Option<String> {
    let mut found = None;
    fn walk(v: &Value, exts: &[&str], out: &mut Option<String>, d: usize) {
        if out.is_some() || d > 3 { return; }
        match v {
            Value::String(t) => { let lt = t.to_lowercase(); if exts.iter().any(|e| lt.ends_with(e)) { *out = Some(t.clone()); } }
            Value::Object(m) => for (k, x) in m { if k != "actions" && k != "layers" { walk(x, exts, out, d + 1); } },
            _ => {}
        }
    }
    walk(l, exts, &mut found, 0);
    found
}

impl Ctx<'_> {
    /// يقص الطبقات (الي ما إلها قناع) بأقنعة المجموعة الحالية: داخل المجموعة منها وبرّا المطروحة.
    fn clip_to_masks(&mut self, ids: &[Id]) {
        let (add, sub) = (self.mask.clone(), self.mask_sub.clone());
        let first = match add.first().or_else(|| sub.first()) { Some(f) => *f, None => return };
        for x in self.im.doc.layers.iter_mut().filter(|x| ids.contains(&x.id) && x.clip.is_none() && !add.contains(&x.id) && !sub.contains(&x.id)) {
            x.clip = Some(first);
            x.clip_invert = add.is_empty();
            x.clip_add = add.iter().skip(1).copied().collect();
            x.clip_sub = if add.is_empty() { sub.iter().skip(1).copied().collect() } else { sub.clone() };
            self.masks += 1;
        }
    }

    /// أوضاع القناع بموهو (مأخوذة من ملفات حقيقية): 0 مقنّعة، 1 بدون، 2 تنضاف للقناع وتنرسم، 3 تنطرح وتنرسم،
    /// 4 تنضاف وما تنرسم، 5 تنطرح وما تنرسم، 6 امسح وأضف، 7 امسح وأضف مخفي.
    fn masking(&mut self, mode: i64, ids: &[Id]) {
        if mode == 0 { self.clip_to_masks(ids); return; }
        if mode == 1 { return; }
        if mode >= 6 { self.mask.clear(); self.mask_sub.clear(); }
        for id in ids {
            let Some(l) = self.im.doc.layer_mut(*id) else { continue };
            let filled = l.cells.iter().any(|cl| cl.strokes.iter().any(|s| s.fill.is_some())) || l.image.is_some();
            if matches!(mode, 4 | 5 | 7) { l.visible = false; }
            if matches!(mode, 3 | 5) { self.mask.retain(|x| x != id); self.mask_sub.push(*id); }
            else if filled { let n = self.mask.len(); self.mask.push(*id); if n > 0 && !self.im.doc.layer(self.mask[0]).is_some_and(|f| f.cells.iter().any(|cl| cl.strokes.iter().any(|s| s.fill.is_some()))) { self.mask.swap(0, n); } }
            else { self.mask.push(*id); }
        }
    }

    fn px(&self, x: f64, y: f64) -> (f32, f32) {
        // تحويل طبقة العظام (حجم وإزاحة ودوران) ينطبق على كل شي تحتها: العظام والأشكال والحركة
        let (x, y) = self.root.apply(x, y);
        (self.cx + x as f32 * self.k, self.cy - y as f32 * self.k)
    }
    /// حجم تحويل طبقة العظام الحالي (للأطوال والإزاحات النسبية وسمك الخط).
    fn rs(&self) -> f32 { (self.root.0[0] * self.root.0[3] - self.root.0[1] * self.root.0[2]).abs().sqrt() as f32 }
    /// دوران طبقة العظام الحالي (وحدات موهو، عكس عقرب الساعة).
    fn rr(&self) -> f64 { self.root.0[1].atan2(self.root.0[0]) }
    /// طبقة العظام مقلوبة (flip أو حجم سالب): المرآة تعكس زوايا العظام ومواضع الأبناء، مو دوران 180°.
    fn mir(&self) -> bool { self.root.0[0] * self.root.0[3] - self.root.0[1] * self.root.0[2] < 0.0 }
    /// زاوية عظمة جذر (وحدات موهو) بعد تحويل طبقة العظام كاملاً (دوران + قلب).
    fn root_ang(&self, a: f64) -> f64 {
        let m = self.root.0; let (s, co) = a.sin_cos();
        (m[1] * co + m[3] * s).atan2(m[0] * co + m[2] * s)
    }
    /// موضع عظمة ابن نسبة لأبوها بإحداثيات ريشة (y لجوه)، مع المرآة.
    fn child_xy(&self, x: f64, y: f64) -> (f32, f32) {
        let k = self.k * self.rs();
        (x as f32 * k, if self.mir() { y as f32 * k } else { -y as f32 * k })
    }
    /// زاوية عظمة ابن (ريشة) من زاوية موهو النسبية، مع المرآة.
    fn child_rot(&self, a: f64) -> f32 { if self.mir() { a as f32 } else { -a as f32 } }
    /// عظام التحكم بالهيكل الحالي (أرقام محلية): عظمة ذكية لوحدها، بدون أب ولا أبناء.
    fn dials(&self) -> Vec<usize> {
        let d = &self.im.doc;
        let here = &self.bones[self.bbase..(self.bbase + self.bcount).min(self.bones.len())];
        (0..self.bcount).filter(|&i| {
            let id = self.bones[self.bbase + i];
            d.smart_bones.iter().any(|s| s.bone == id) && d.bone(id).map_or(false, |b| b.parent.map_or(true, |p| !here.contains(&p))) && !d.bones.iter().any(|b| b.parent == Some(id))
        }).collect()
    }
    /// أقرب عظمة لنقطة (للنقاط غير المربوطة بعظمة معيّنة).
    fn nearest(&self, p: (f32, f32)) -> Option<usize> { self.nearest_in(p, &[]) }
    /// أقرب عظمة من عظام الهيكل الحالي بس، ومن ضمن `only` (أرقام موهو المحلية) إذا مو فارغة.
    fn nearest_in(&self, p: (f32, f32), only: &[usize]) -> Option<usize> {
        let mut best = None; let mut bd = f32::MAX;
        let end = (self.bbase + self.bcount).min(self.bone_seg.len());
        // مثل موهو: الربط المرن بس للعظام الي إلها قوة (> 0)؛ إذا ماكو ولا وحدة، كل العظام
        let strong = self.bone_str[self.bbase.min(end)..end].iter().any(|s| *s > 0.0);
        // كلها بقوة صفر وبيها عظام ذكية (دراجة: مقود ولف): بموهو ما تسحب شي. نربط الرسم بالعظمة الأصل مو بعظام التحكم حتى ما يطير
        if only.is_empty() && !strong {
            let d = &self.im.doc;
            let smart = |i: usize| d.smart_bones.iter().any(|s| s.bone == self.bones[i]);
            if (self.bbase.min(end)..end).any(smart) {
                return (self.bbase.min(end)..end).find(|&i| !smart(i) && d.bone(self.bones[i]).map_or(false, |b| b.parent.is_none()));
            }
        }
        for i in self.bbase.min(end)..end {
            if !only.is_empty() && !only.contains(&(i - self.bbase)) { continue; }
            if only.is_empty() && strong && self.bone_str[i] <= 0.0 { continue; }
            let (a, b) = self.bone_seg[i];
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let l2 = dx * dx + dy * dy;
            let t = if l2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
            let (qx, qy) = (a.0 + dx * t - p.0, a.1 + dy * t - p.1);
            let d = qx * qx + qy * qy;
            if d < bd { bd = d; best = Some(i); }
        }
        best
    }
}

/// حالة قناة نعم/لا (قلب العظمة) عند إطار: قيمة آخر مفتاح.
pub(super) fn flip_at(ch: Option<&Value>, t: f64) -> bool {
    let (Some(w), Some(v)) = (ch.and_then(|c| c.get("when")).and_then(|a| a.as_array()), ch.and_then(|c| c.get("val")).and_then(|a| a.as_array())) else { return ch.and_then(|c| c.as_bool()).unwrap_or(false) };
    let i = w.iter().take_while(|x| x.as_f64().unwrap_or(0.0) <= t + 1e-6).count().max(1) - 1;
    v.get(i).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// يبني الهيكل من طبقة عظام موهو.
/// هيكل جوّا هيكل (راس، رجل، ذراع بطبقة عظام لوحدها) مربوط بعظمة من الهيكل الأب: جذوره تصير أولاد لهاي العظمة حتى يتحرك
/// وياها مثل موهو. القيم تنتقل من إحداثيات اللوحة لإحداثيات العظمة بدون ما يتغير وضع الراحة.
struct Adopt { id: Id, inv: crate::geom::Affine, ang: f32, mir: bool }
impl Adopt {
    fn new(doc: &Document, id: Id) -> Option<Adopt> {
        let w = crate::rig::world(doc, &crate::rig::rest_locals(doc))[doc.bone_index(id)?];
        Some(Adopt { id, inv: w.invert()?, ang: w.angle(), mir: w.det() < 0.0 })
    }
    fn xy(&self, p: (f32, f32)) -> (f32, f32) { self.inv.apply(p.0, p.1) }
    fn dir(&self, p: (f32, f32)) -> (f32, f32) { let (o, q) = (self.inv.apply(0.0, 0.0), self.inv.apply(p.0, p.1)); (q.0 - o.0, q.1 - o.1) }
    fn rot(&self, a: f32) -> f32 { if self.mir { self.ang - a } else { a - self.ang } }
    fn sy(&self, v: f32) -> f32 { if self.mir { -v } else { v } }
}

fn skeleton(c: &mut Ctx, layer: &Value, on_bone: Option<Id>) -> usize {
    let Some(bs) = layer.pointer("/skeleton/bones").and_then(|b| b.as_array()) else { return 0 };
    if bs.is_empty() { return 0; }
    let base = c.bones.len();
    let is_root = |b: &Value| b.get("parent").and_then(|p| p.as_i64()).unwrap_or(-1) < 0;
    let adopt = on_bone.and_then(|b| Adopt::new(&c.im.doc, b));
    for _ in bs { let id = c.im.doc.alloc(); c.bones.push(id); }
    c.rigs.push(serde_json::json!({
        "uuid": layer.get("uuid").and_then(|u| u.as_str()).unwrap_or(""), "name": layer.get("name").and_then(|u| u.as_str()).unwrap_or(""),
        "ids": c.bones[base..].to_vec(), "root": c.root.0.to_vec(),
        "up": adopt.as_ref().and_then(|u| u.inv.invert()).map(|w| vec![w.a, w.b, w.c, w.d, w.tx, w.ty]),
    }));
    // الموضع بالعالم (وحدات موهو، y لفوگ) لكل عظمة حتى نحسب أقرب عظمة
    let mut world: Vec<Option<(f64, f64, f64)>> = vec![None; bs.len()];
    fn wpos(i: usize, bs: &[Value], world: &mut Vec<Option<(f64, f64, f64)>>, depth: usize) -> (f64, f64, f64) {
        if let Some(w) = world[i] { return w; }
        let b = &bs[i];
        let (x, y) = xy0(b.get("anim_pos"));
        let a = f0(b.get("anim_angle"), 0.0);
        let p = b.get("parent").and_then(|p| p.as_i64()).unwrap_or(-1);
        let r = if p >= 0 && (p as usize) < bs.len() && depth < 256 {
            let (px, py, pa) = wpos(p as usize, bs, world, depth + 1);
            let (s, co) = pa.sin_cos();
            (px + x * co - y * s, py + x * s + y * co, pa + a)
        } else { (x, y, a) };
        world[i] = Some(r);
        r
    }
    for (i, b) in bs.iter().enumerate() {
        let (x, y) = xy0(b.get("anim_pos"));
        let a = f0(b.get("anim_angle"), 0.0);
        let len = f0(b.get("length"), 0.1) as f32 * c.k * c.rs();
        let p = b.get("parent").and_then(|p| p.as_i64()).unwrap_or(-1);
        let parent = if p >= 0 && (p as usize) < bs.len() { Some(c.bones[base + p as usize]) } else { None };
        // الجذر بإحداثيات المشهد، والأبناء نسبة للأب (y مقلوبة والزاوية سالبة)
        let (bx, by) = if parent.is_none() { c.px(x, y) } else { c.child_xy(x, y) };
        // الزاوية بريشة (Bone::new ياخذ سالب زاوية موهو)
        let a = if parent.is_none() { c.root_ang(a) } else { -(c.child_rot(a) as f64) };
        let name = b.get("name").and_then(|n| n.as_str()).unwrap_or("عظمة").to_string();
        let up = if parent.is_none() { adopt.as_ref() } else { None };
        let (bx, by) = up.map_or((bx, by), |u| u.xy((bx, by)));
        let rot = up.map_or(-a as f32, |u| u.rot(-a as f32));
        let mut bone = Bone::new(c.bones[base + i], &name, parent.or(up.map(|u| u.id)), bx, by, rot, len.max(1.0));
        // قلب العظمة (flip): أفقي = مرآة على طولها، عمودي = مرآة حواليها (القندرة تدور للجهة الثانية ويا الي وراها)
        let flip = |k: &str| b.get(k).map(v0).and_then(|v| v.as_bool()).unwrap_or(false);
        bone.sx = f0(b.get("anim_scale"), 1.0) as f32 * if flip("flip_h") { -1.0 } else { 1.0 };
        bone.sy = if flip("flip_v") { -1.0 } else { 1.0 };
        if let Some(u) = up { bone.sy = u.sy(bone.sy); }
        bone.hidden = b.get("hidden").and_then(|h| h.as_bool()).unwrap_or(false) || b.get("shy").and_then(|h| h.as_bool()).unwrap_or(false);
        bone.fixed_angle = parent.is_some() && b.get("fixed_angle").and_then(|v| v.as_bool()).unwrap_or(false);
        bone.solo_scale = true;
        // وضع التكبير 2 = «مط وكبس» بموهو، وقوته squash_stretch_scaling
        if b.get("scaling_mode").and_then(|v| v.as_i64()) == Some(2) { bone.squash = (f0(b.get("squash_stretch_scaling"), 1.0) as f32).clamp(0.0, 4.0); }
        if b.get("constraints").and_then(|v| v.as_bool()).unwrap_or(false) {
            let (lo, hi) = (f0(b.get("min_constraint"), -3.14) as f32, f0(b.get("max_constraint"), 3.14) as f32);
            // موهو يقيس الحدود من زاوية العظمة بالرسم، وريشة من الصفر: بدون هالجمع الـIK يرفع رجل مرسومة نازلة
            bone.limit = Some([rot - hi, rot - lo]);
        }
        c.im.doc.bones.push(bone);
        let (wx, wy, wa) = wpos(i, bs, &mut world, 0);
        let l = f0(b.get("length"), 0.1);
        c.bone_seg.push((c.px(wx, wy), c.px(wx + l * wa.cos(), wy + l * wa.sin())));
        c.bone_str.push(f0(b.get("strength"), 1.0) as f32);
    }
    // فيزياء موهو (ديناميكية الزاوية)، أهداف العظام (IK مثل تثبيت الرجل)، والتحكم بزاوية عظمة ثانية
    let on = |v: Option<&Value>| match v { Some(Value::Bool(b)) => *b, Some(x) => x.get("val").and_then(|a| a.as_array()).map_or(false, |a| a.iter().any(|b| b.as_bool() == Some(true))), None => false };
    for (i, b) in bs.iter().enumerate() {
        let id = c.bones[base + i];
        if on(b.get("bone_dynamics")) && b.get("angle_dynamics").and_then(|v| v.as_bool()).unwrap_or(false) {
            let spring = f0(b.get("spring_force"), 2.0) as f32;
            let damp = f0(b.get("damping_force"), 1.0) as f32;
            let fid = c.im.doc.alloc();
            c.im.doc.fx.push(crate::fx::Fx::Spring { id: fid, bone: id, stiffness: (spring / 10.0).clamp(0.02, 0.6), damping: (damp * 0.15).clamp(0.05, 0.9), gravity: 0.0, wind: 0.0, influence: 1.0, collide: false });
            c.dynamics += 1;
        }
        // الهدف: قناة (ممكن تتحرك)؛ ناخذ أول عظمة هدف بيها
        let tgt = match b.get("target_bone") {
            Some(Value::Number(n)) => n.as_f64(),
            Some(v) => v.get("val").and_then(|a| a.as_array()).and_then(|a| a.iter().filter_map(|x| x.as_f64()).find(|t| *t >= 0.0)),
            None => None,
        }.unwrap_or(-1.0);
        if tgt >= 0.0 && (tgt as usize) < bs.len() && tgt as usize != i {
            let target = c.bones[base + tgt as usize];
            let p = b.get("parent").and_then(|p| p.as_i64()).unwrap_or(-1);
            let mut chain = vec![id];
            // الأب يشترك بالحل بس إذا الهدف مو محمول عليه (تدويره يحرك الهدف وياه، وموهو ما يدوّره): مثل عظمة تحكم الجسم كله
            let above = |a: usize| { let (mut q, mut n) = (tgt as usize, 0); loop { if q == a { return true; } let u = bs[q].get("parent").and_then(|p| p.as_i64()).unwrap_or(-1); if u < 0 || u as usize >= bs.len() || n > bs.len() { return false; } q = u as usize; n += 1; } };
            let free = p >= 0 && (p as usize) < bs.len() && !above(p as usize);
            if free { chain.insert(0, c.bones[base + p as usize]); }
            if !free && !above(i) {
                let fid = c.im.doc.alloc();
                c.im.doc.fx.push(crate::fx::Fx::LookAt { id: fid, bone: id, target, offset: 0.0, influence: 1.0, delay: 0.0 });
            }
            if chain.len() == 2 {
                let cid = c.im.doc.alloc();
                let nm = format!("هدف {}", b.get("name").and_then(|n| n.as_str()).unwrap_or(""));
                c.im.doc.ik_chains.push(IkChain { id: cid, name: nm, bones: chain, bend: 0.0 });
                let fid = c.im.doc.alloc();
                c.im.doc.fx.push(crate::fx::Fx::IkPin { id: fid, chain: cid, target, blend: vec![], pole: None });
                c.targets.push(cid);
            }
        }
        let acp = b.get("angle_control_parent").and_then(|v| v.as_i64()).unwrap_or(-1);
        if acp >= 0 && (acp as usize) < bs.len() && acp as usize != i {
            let fid = c.im.doc.alloc();
            c.im.doc.fx.push(crate::fx::Fx::CopyRot { id: fid, bone: id, source: c.bones[base + acp as usize], factor: f0(b.get("angle_control_scale"), 1.0) as f32, offset: 0.0, delay: 0.0 });
            c.controls += 1;
        }
        // التحكم بالموضع والحجم: تغيّر عظمة المصدر عن وضعها × النسبة ينضاف لهاي العظمة (مثل قزحية تتبع عصا التحكم)
        let src = |k: &str| b.get(k).and_then(|v| v.as_i64()).filter(|p| *p >= 0 && (*p as usize) < bs.len() && *p as usize != i).map(|p| (p as usize, c.bones[base + p as usize]));
        let (ps, ss) = (src("pos_control_parent"), src("scale_control_parent"));
        let mut drive = vec![];
        if let Some((pi, sid)) = ps {
            let (kx, ky) = match b.get("pos_control_scale") { Some(v) => xy0(Some(v)), None => (1.0, 1.0) };
            // الجذور بإحداثيات المشهد والأبناء بإحداثيات الأب: نحوّل النسبة إذا اختلف النوع
            let unit = |b: &Value| if is_root(b) { let (o, p, q) = (c.px(0.0, 0.0), c.px(1.0, 0.0), c.px(0.0, 1.0)); (p.0 - o.0, q.1 - o.1) } else { c.child_xy(1.0, 1.0) };
            let (ub, us) = (unit(b), unit(&bs[pi]));
            for (ch, k, u, w) in [(Channel::X, kx, ub.0, us.0), (Channel::Y, ky, ub.1, us.1)] {
                if k.abs() > 1e-6 && w.abs() > 1e-6 { drive.push((ch, sid, k as f32 * u / w)); }
            }
        }
        if let Some((_, sid)) = ss {
            let k = f0(b.get("scale_control_scale"), 1.0) as f32;
            if k.abs() > 1e-6 { drive.push((Channel::Sx, sid, k)); }
        }
        if !drive.is_empty() { c.controls += 1; }
        for (ch, sid, k) in drive {
            let fid = c.im.doc.alloc();
            c.im.doc.fx.push(crate::fx::Fx::Driver { id: fid, bone: id, channel: ch, source: sid, source_channel: ch, factor: k, offset: 0.0 });
        }
    }
    // العظام الذكية: حركة باسم العظمة، وقتها يتحدد من زاوية العظمة نفسها (حية بريشة مثل موهو)
    for (i, b) in bs.iter().enumerate() {
        let Some(bname) = b.get("name").and_then(|n| n.as_str()) else { continue };
        let Some(main) = b.get("anim_angle") else { continue };
        // موهو يخلي للعظمة الذكية حركتين: «اسم» لجهة و«اسم 2» للجهة الثانية (مثل لف الراس يمين ويسار)
        for name in [bname.to_string(), format!("{bname} 2")] {
        let name = name.as_str();
        let Some(own) = action(main, name) else { continue };
        let (Some(w), Some(v)) = (own.get("when").and_then(|a| a.as_array()), own.get("val").and_then(|a| a.as_array())) else { continue };
        let kt: Vec<f64> = w.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
        let kv: Vec<f64> = v.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect();
        if kt.len() < 2 || kv.len() != kt.len() { continue; }
        let tmax = kt.iter().cloned().fold(0.0, f64::max);
        if tmax <= 0.0 { continue; }
        // أوقات الحالات: كل إطار من الحركة (لحد 48) + أوقات مفاتيحها
        let n = (tmax.ceil() as usize).clamp(1, 48);
        let mut ts: Vec<f64> = (0..=n).map(|k| tmax * k as f64 / n as f64).chain(kt.iter().cloned()).collect();
        ts.sort_by(|a, b| a.fcmp(b));
        ts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        // المنحنى ينقاس من وضع العظمة بريشة: الزاوية بموهو ممكن تكون 270° أو الطبقة مقلوبة، والفرق بس هو الي يهم
        let a0 = sample(main, 0.0).first().copied().unwrap_or(kv[0]);
        let rest = c.im.doc.bone(c.bones[base + i]).map_or(c.child_rot(a0), |b| b.rot);
        let flip = is_root(b) && adopt.as_ref().map_or(false, |u| u.mir);
        let curve: Vec<[f32; 2]> = kt.iter().zip(&kv).map(|(t, a)| {
            let d = c.child_rot(*a) - c.child_rot(a0);
            [rest + if flip { -d } else { d }, *t as f32]
        }).collect();
        let samples: Vec<SmartSample> = ts.iter().map(|t| SmartSample { t: *t as f32, ..Default::default() }).collect();
        c.im.doc.smart_bones.push(SmartBone { bone: c.bones[base + i], name: name.to_string(), curve, samples, paint: vec![], alpha: vec![], grad: vec![] });
        c.smart.push((name.to_string(), c.im.doc.smart_bones.len() - 1));
        }
    }
    // أثر كل عظمة ذكية على عظام الهيكل: فرق الحالة عن بدايتها (موضع، زاوية، حجم)
    for (an, si) in c.smart.clone() {
        let ts: Vec<f64> = c.im.doc.smart_bones[si].samples.iter().map(|s| s.t as f64).collect();
        for (i, b) in bs.iter().enumerate() {
            let (pa, aa, sa) = (b.get("anim_pos").and_then(|ch| action(ch, &an)), b.get("anim_angle").and_then(|ch| action(ch, &an)), b.get("anim_scale").and_then(|ch| action(ch, &an)));
            if pa.is_none() && aa.is_none() && sa.is_none() { continue; }
            let own_driver = c.im.doc.smart_bones[si].bone == c.bones[base + i];
            let d0 = |ch: Option<&Value>, t: f64, k: usize| ch.map(|p| sample(p, t).get(k).copied().unwrap_or(0.0) - sample(p, 0.0).get(k).copied().unwrap_or(0.0)).unwrap_or(0.0);
            let ds: Vec<[f32; 4]> = ts.iter().map(|&t| {
                let (mut dx, mut dy) = c.child_xy(d0(pa, t, 0), d0(pa, t, 1));
                let mut da = c.child_rot(d0(aa, t, 0));
                if let Some(u) = adopt.as_ref().filter(|_| is_root(b)) { (dx, dy) = u.dir((dx, dy)); if u.mir { da = -da; } }
                [dx, dy, if own_driver { 0.0 } else { da }, d0(sa, t, 0) as f32]
            }).collect();
            if ds.iter().all(|d| d.iter().all(|x| x.abs() < 1e-5)) { continue; }
            let id = c.bones[base + i];
            for (s, d) in c.im.doc.smart_bones[si].samples.iter_mut().zip(ds) { s.bones.push((id, d)); }
        }
    }
    // الحركة على الخط الزمني (القيم الأساسية بس؛ أثر العظام الذكية يتحسب حي)
    let n = c.frames as usize;
    for (i, b) in bs.iter().enumerate() {
        let id = c.bones[base + i];
        let root = is_root(b);
        let up = if root { adopt.as_ref() } else { None };
        let rest = c.im.doc.bones.iter().find(|x| x.id == id).map(|x| (x.x, x.y, x.rot, x.sx, x.sy)).unwrap();
        let a_rest = f0(b.get("anim_angle"), 0.0);
        let val = |key: &str, r: usize, c: &Ctx| -> Vec<f64> { b.get(key).map(|ch| sample(ch, (c.frame_of + r as i64) as f64)).unwrap_or_default() };
        let mut chans: Vec<(Channel, Vec<f32>)> = vec![(Channel::X, vec![]), (Channel::Y, vec![]), (Channel::Rot, vec![]), (Channel::Sx, vec![]), (Channel::Sy, vec![])];
        for r in 0..n {
            let p = val("anim_pos", r, c);
            let (x, y) = (p.first().copied().unwrap_or(0.0), p.get(1).copied().unwrap_or(0.0));
            let (px, py) = if root { c.px(x, y) } else { c.child_xy(x, y) };
            let (px, py) = up.map_or((px, py), |u| u.xy((px, py)));
            chans[0].1.push(px); chans[1].1.push(py);
            let a = val("anim_angle", r, c).first().copied().unwrap_or(0.0);
            // الجذر: زاوية الاتجاه ترجع بين ±180°، فنرجّعها لأقرب لفّة من الفرق الحقيقي عن وضع البداية (حتى ما تنط لفة كاملة)
            let v = if root {
                let v = -(c.root_ang(a) as f32);
                let v = up.map_or(v, |u| u.rot(v));
                let d = c.child_rot(a) - c.child_rot(a_rest);
                let want = rest.2 + if up.map_or(false, |u| u.mir) { -d } else { d };
                v + ((want - v) / std::f32::consts::TAU).round() * std::f32::consts::TAU
            } else { c.child_rot(a) };
            chans[2].1.push(v);
            // القلب بموهو خطوة (مو تدريجي): آخر مفتاح قبل الإطار
            let t = (c.frame_of + r as i64) as f64;
            let flip = |k: &str| if flip_at(b.get(k), t) { -1.0f32 } else { 1.0 };
            chans[3].1.push(val("anim_scale", r, c).first().copied().unwrap_or(1.0) as f32 * flip("flip_h"));
            chans[4].1.push(up.map_or(flip("flip_v"), |u| u.sy(flip("flip_v"))));
        }
        let rests = [rest.0, rest.1, rest.2, rest.3, rest.4];
        for (ci, (ch, vals)) in chans.into_iter().enumerate() {
            let tol = if ci < 2 { 0.05 } else { 0.0005 };
            if vals.iter().all(|v| (v - rests[ci]).abs() < tol) { continue; }
            let mut keys = super::sparse_keys(&vals, tol * 0.5);
            // بين الموجب والسالب ما يمر بالصفر (العظمة ما تنضغط): قفزة
            for i in 1..keys.len() { if ci >= 3 && keys[i - 1].value * keys[i].value < 0.0 { keys[i - 1].interp = Interp::Step; } }
            c.im.doc.tracks.push(Track { target: Target::Bone(id), channel: ch, keys });
        }
    }
    bs.len()
}

/// منحنى موهو → قطع بيزيه بين نقاطه (المقابض من النعومة والأوزان والإزاحات).
struct CurveGeo { pts: Vec<usize>, closed: bool, on: Vec<bool>, h_out: Vec<(f32, f32)>, h_in: Vec<(f32, f32)> }

fn curve_geo(cv: &Value, pos: &[(f32, f32)], mirror: bool) -> Option<CurveGeo> {
    let cps = cv.get("points")?.as_array()?;
    let closed = cv.get("closed").and_then(|b| b.as_bool()).unwrap_or(false);
    let pts: Vec<usize> = cps.iter().filter_map(|p| p.get("point")?.as_u64().map(|x| x as usize)).filter(|&i| i < pos.len()).collect();
    if pts.len() < 2 || pts.len() != cps.len() { return None; }
    let n = pts.len();
    let mut h_out = vec![(0.0, 0.0); n]; let mut h_in = vec![(0.0, 0.0); n]; let mut on = vec![true; n];
    let rot = |v: (f32, f32), a: f32| { let (s, c) = a.sin_cos(); (v.0 * c - v.1 * s, v.0 * s + v.1 * c) };
    for i in 0..n {
        let cp = &cps[i];
        on[i] = cp.get("segments_on").and_then(|b| b.as_bool()).unwrap_or(true);
        let sm = f0(cp.get("smoothness"), 0.3) as f32;
        let (wi, wo) = (f0(cp.get("weight_in"), 1.0) as f32, f0(cp.get("weight_out"), 1.0) as f32);
        // الإزاحة بموهو بزاوية y لفوگ؛ إحنا y لجوه فنعكسها
        // الطبقة المقلوبة (مرآة) تعكس اتجاه دوران المقابض
        let sg = if mirror { 1.0 } else { -1.0 };
        let (oi, oo) = (sg * f0(cp.get("offset_in"), 0.0) as f32, sg * f0(cp.get("offset_out"), 0.0) as f32);
        let p = pos[pts[i]];
        let prev = if i > 0 { Some(pos[pts[i - 1]]) } else if closed { Some(pos[pts[n - 1]]) } else { None };
        let next = if i + 1 < n { Some(pos[pts[i + 1]]) } else if closed { Some(pos[pts[0]]) } else { None };
        let (a, b) = (prev.unwrap_or(p), next.unwrap_or(p));
        // موهو يقيس مقابض النقطة من منصّف الزاوية بين القطعتين (مو من الوتر بين الجارتين):
        // الفرق يبين بالقطع المختلفة الطول، والوتر يخنق السيقان والأذرع عند الركبة والكوع.
        let unit = |v: (f32, f32)| { let l = v.0.hypot(v.1); if l > 1e-6 { Some((v.0 / l, v.1 / l)) } else { None } };
        let t = match (unit((p.0 - a.0, p.1 - a.1)), unit((b.0 - p.0, b.1 - p.1))) {
            (Some(i), Some(o)) => unit((i.0 + o.0, i.1 + o.1)).filter(|_| i.0 * o.0 + i.1 * o.1 > -0.99999)
                // رجعة 180 درجة (شكل ورقة بنقطتين): عمودي على القطعة
                .unwrap_or(if mirror { (-i.1, i.0) } else { (i.1, -i.0) }),
            (Some(v), None) | (None, Some(v)) => v,
            _ => (0.0, 0.0),
        };
        let lo = next.map(|q| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt()).unwrap_or(0.0);
        let li = prev.map(|q| ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2)).sqrt()).unwrap_or(0.0);
        let to = rot(t, oo); let ti = rot(t, oi);
        h_out[i] = (p.0 + to.0 * sm * wo * lo, p.1 + to.1 * sm * wo * lo);
        h_in[i] = (p.0 - ti.0 * sm * wi * li, p.1 - ti.1 * sm * wi * li);
    }
    Some(CurveGeo { pts, closed, on, h_out, h_in })
}

/// نقاط القطعة s من المنحنى (من نقطة s إلى s+1)، ويا معامل t لكل نقطة (للربط المتدرج).
fn segment(g: &CurveGeo, s: usize, pos: &[(f32, f32)], fixed: Option<usize>) -> Option<(usize, usize, Vec<Samp>)> {
    let n = g.pts.len();
    if s >= n { return None; } // رقم قطعة فاسد بالملف
    let e = if s + 1 < n { s + 1 } else if g.closed { 0 } else { return None };
    let (p0, p3) = (pos[g.pts[s]], pos[g.pts[e]]);
    let (p1, p2) = (g.h_out[s], g.h_in[e]);
    let len = ((p3.0 - p0.0).powi(2) + (p3.1 - p0.1).powi(2)).sqrt();
    // عدد النقاط ثابت لنفس القطعة حتى يتطابق الشكل بكل حالات العظام الذكية
    // ويتبع الانحناء: أقصى بعد بين الوتر والقوس 0.12 بكسل، حتى الأشكال الصغيرة (أصابع، عيون) تبقى مدورة بالتكبير وتصدير 4K
    let bow = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (a.0 - 2.0 * b.0 + c.0).hypot(a.1 - 2.0 * b.1 + c.1);
    let curved = (0.75 * bow(p0, p1, p2).max(bow(p1, p2, p3)) / 0.12).sqrt().ceil();
    let steps = fixed.unwrap_or(((len / 5.0) as usize).max(if curved.is_finite() { curved as usize } else { 2 }).clamp(2, 24));
    let mut out = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        let p = (a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1);
        // نصف بيزيه الأول (النقطة ومقبضها) يتبع عظمة البداية، والثاني يتبع عظمة النهاية
        let (wa, wb) = (a + b, c + d);
        let xa = if wa > 1e-6 { ((a * p0.0 + b * p1.0) / wa, (a * p0.1 + b * p1.1) / wa) } else { p };
        let xb = if wb > 1e-6 { ((c * p2.0 + d * p3.0) / wb, (c * p2.1 + d * p3.1) / wb) } else { p };
        out.push((p, t, [xa.0 - p.0, xa.1 - p.1, xb.0 - p.0, xb.1 - p.1]));
    }
    Some((g.pts[s], g.pts[e], out))
}

/// نقطة على منحني: الموضع، معامل t، وإزاحتي الراحة لعظمة البداية والنهاية.
type Samp = ((f32, f32), f32, [f32; 4]);

/// ربط نقطة بين عظمتين بطريقة بيزيه (وزن برنشتاين + موضع راحة لكل عظمة).
fn skin_bez(a: Option<Id>, b: Option<Id>, t: f32, o: [f32; 4]) -> Option<SkinW> {
    match (a, b) {
        (Some(x), Some(y)) if x != y => {
            let wa = (1.0 - t) * (1.0 - t) * (1.0 + 2.0 * t);
            let mut w = SkinW::two(x, wa, y, 1.0 - wa);
            w.d0 = [o[0], o[1]]; w.d1 = [o[2], o[3]];
            if wa <= 0.0 { w = SkinW::two(y, 1.0, 0, 0.0); w.d0 = [o[2], o[3]]; }
            else if wa >= 1.0 { w = SkinW::two(x, 1.0, 0, 0.0); w.d0 = [o[0], o[1]]; }
            Some(w)
        }
        _ => skin_for(a, b, t),
    }
}

/// يربط كل نقطة مرسومة بالعظام: القطعة بين نقطة على عظمة A ونقطة على عظمة B تنمزج بالتدريج.
fn skin_for(a: Option<Id>, b: Option<Id>, t: f32) -> Option<SkinW> {
    match (a, b) {
        (Some(x), Some(y)) if x == y => Some(SkinW::from_pairs(vec![(x, 1.0)])),
        (Some(x), Some(y)) => Some(SkinW::from_pairs(vec![(x, 1.0 - t), (y, t)])),
        (Some(x), None) | (None, Some(x)) => Some(SkinW::from_pairs(vec![(x, 1.0)])),
        _ => None,
    }
}

/// أسماء الحركات الذكية الموجودة داخل قيمة JSON (قنوات بداخلها actions).
fn actions_in(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if let Some(a) = m.get("actions").and_then(|a| a.as_array()) {
                for x in a {
                    if let Some(n) = x.get("name").and_then(|n| n.as_str()) {
                        if x.get("pose").map(|p| p.is_object()).unwrap_or(false) && !out.iter().any(|o| o == n) { out.push(n.into()); }
                    }
                }
            }
            for (k, x) in m { if k != "actions" { actions_in(x, out); } }
        }
        Value::Array(a) => for x in a { actions_in(x, out); },
        _ => {}
    }
}
/// الحركات الذكية الي تغيّر رسم هاي الطبقة: نقاطها ومنحنياتها وسمكها، أو تحويلها وتحويل آبائها.
fn shape_actions(l: &Value, chain: &[&Value]) -> Vec<String> {
    let mut v = vec![];
    if let Some(m) = l.get("mesh") { actions_in(m, &mut v); }
    for x in chain.iter().copied().chain(std::iter::once(l)) { if let Some(t) = x.get("transforms") { actions_in(t, &mut v); } }
    v
}

type Steps = HashMap<(usize, usize), usize>;

/// تدرج موهو: يبدي من (مركز حدود الشكل + الإزاحة) لفوق عند زاوية صفر، وطوله = التكبير × نصف أكبر بُعد.
fn moho_gradient(f: &Value, sh: &Value, points: &[Value], used: &[usize], map: &dyn Fn(f64, f64) -> (f32, f32)) -> Option<(u32, crate::model::Gradient)> {
    let mut stops: Vec<(f32, u32)> = f.get("gradients")?.as_array()?.iter().filter_map(|g| Some((f0(g.get("location"), 0.0) as f32, argb(color(g.get("color"))?)))).collect();
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, last) = (*stops.first()?, *stops.last()?);
    // إذا مكان الألوان يتحرك بعظمة ذكية نخلي الطرفين دايماً حتى عدد الألوان ما يتغير بين الحالات
    let moves = f.get("gradients").and_then(|g| g.as_array()).map_or(false, |a| a.iter().any(|g| g.pointer("/location/actions").and_then(|x| x.as_array()).map_or(false, |x| !x.is_empty())));
    if first.0 > 0.0 || moves { stops.insert(0, (0.0, first.1)); }
    if last.0 < 1.0 || moves { stops.push((1.0, last.1)); }
    let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for (x, y) in used.iter().filter_map(|i| points.get(*i)).map(|p| xy0(p.get("position"))) { lo = (lo.0.min(x), lo.1.min(y)); hi = (hi.0.max(x), hi.1.max(y)); }
    if lo.0 > hi.0 { return None; }
    let (rot, sc) = (f0(sh.get("effect_rotation"), 0.0), f0(sh.get("effect_scale"), 1.0));
    let of = sh.get("effect_offset").map(|o| xy0(Some(o))).unwrap_or((0.0, 0.0));
    let (cr, sr) = (rot.cos(), rot.sin());
    let r = sc * (hi.0 - lo.0).max(hi.1 - lo.1) / 2.0;
    let kind = f.get("gradient_type").and_then(|v| v.as_i64()).unwrap_or(0);
    let a = ((lo.0 + hi.0) / 2.0 + of.0, (lo.1 + hi.1) / 2.0 + of.1);
    // اتجاه المقبض: زاوية صفر = لفوق (متطابق ويا معاينات موهو رقمياً)
    let (cr, sr) = (-sr, cr);
    let (c0, mut g) = crate::model::Gradient::from_stops(kind == 1, 0.0, &stops);
    let (p, q) = (map(a.0, a.1), map(a.0 + cr * r, a.1 + sr * r));
    g.line = Some([p.0, p.1, q.0, q.1]);
    Some((c0, g))
}

/// مفتاح قناع القص بجدول الخطوات (فوگ أرقام المنحنيات الحقيقية).
const TRIM: usize = 1 << 20;
/// مفتاح قرارات الثقوب (أي حلقة ثقب بأي حلقة ووين الجسر) لكل شكل: تنحسب مرة بوضع البداية حتى عدد الخطوط يبقى ثابت بكل حالة.
const HOLE: usize = 1 << 24;

fn mesh_layer(c: &mut Ctx, l: &Value, layer_bone: Option<Id>, styles: &HashMap<String, Value>, rest: bool, chain: &[&Value], steps: &mut Steps) -> Vec<Stroke> {
    let mut out = vec![];
    let mut seams: Vec<Id> = vec![];
    let xf = chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x)));
    let Some(m) = l.get("mesh") else { return out };
    let Some(points) = m.get("points").and_then(|p| p.as_array()) else { return out };
    // تحويل الطبقة مع كل آبائها (مجاميع وطبقات تبديل)
    let lm = xf.mul(&Aff::of_layer(l));
    let xf = |x: f64, y: f64| lm.apply(x, y);
    // سمك الخط يتصغر/يتكبر ويا حجم الطبقة مثل موهو
    let lscale = (lm.0[0] * lm.0[3] - lm.0[1] * lm.0[2]).abs().sqrt() as f32 * c.rs();
    let pos: Vec<(f32, f32)> = points.iter().map(|p| {
        let (x, y) = xy0(p.get("position"));
        let (x, y) = xf(x, y); c.px(x, y)
    }).collect();
    // العظام المسموحة لهاي الطبقة (flexi_bone_subset)؛ إذا فارغة وهي تتشوه بمنحني، ناخذ عظام المنحني
    let uuid = |x: &Value| x.get("uuid").and_then(|u| u.as_str()).unwrap_or("").to_string();
    let mut only: Vec<usize> = c.flexi.get(&uuid(l)).cloned().unwrap_or_default();
    if only.is_empty() {
        if let Some(du) = l.get("distortion_layer_uuid").and_then(|u| u.as_str()).filter(|u| !u.is_empty()) {
            only = c.flexi.get(du).cloned().unwrap_or_default();
        }
    }
    // عظام التحكم (قرص الشفايف، الرمش...) ما تتشارك نقاط طبقة وحدة ويا عظام الجسم: وإلا القرص ينمط لما الجسم يتحرك،
    // أو قطعة من الجسم تنسحب لما القرص يدور.
    // الطبقة (أو مجموعتها) مربوطة بعظمة: كلها تتحرك وياها قطعة وحدة، وأرقام العظام القديمة على النقاط (تبقى من نسخ الطبقة،
    // مثل ركبة يمين منسوخة من اليسار) ما تنحسب. بس إذا الربط بهيكل أعلى (راس بيه عظام أذن خاصة بيه، كف بأصابع) نقاطه تبقى على عظامه،
    // والنقطة بلا ربط تتبع أقرب عظمة من هيكلها مثل موهو مو عظمة الذراع الي شايل الكف (وإلا الكف ينمط للكوع لما الأصابع تتحرك).
    let end = (c.bbase + c.bcount).min(c.bones.len());
    let whole = layer_bone.map_or(false, |b| c.bones[c.bbase.min(end)..end].contains(&b));
    let fixed = if whole || c.bcount == 0 { layer_bone } else { None };
    if only.is_empty() && fixed.is_none() && c.in_bones > 0 {
        let dials = c.dials();
        if !dials.is_empty() {
            let auto: Vec<usize> = points.iter().zip(&pos).filter(|(p, _)| p.get("parent").and_then(|v| v.as_i64()).unwrap_or(-1) < 0)
                .filter_map(|(_, &q)| c.nearest_in(q, &[])).map(|k| k - c.bbase).collect();
            let on_dials = auto.iter().filter(|i| dials.contains(i)).count();
            if on_dials * 2 > auto.len() {
                if let Some(&d) = dials.iter().max_by_key(|d| auto.iter().filter(|i| i == d).count()) { only = vec![d]; }
            } else if on_dials > 0 {
                only = (0..c.bcount).filter(|i| !dials.contains(i)).collect();
            }
        }
    }
    let pbone: Vec<Option<Id>> = points.iter().zip(&pos).map(|(p, &q)| {
        let i = if whole { -1 } else { p.get("parent").and_then(|v| v.as_i64()).unwrap_or(-1) };
        if i >= 0 && (i as usize) < c.bcount { Some(c.bones[c.bbase + i as usize]) }
        else if fixed.is_some() { fixed }
        else if c.in_bones > 0 { c.nearest_in(q, &only).or_else(|| c.nearest_in(q, &[])).map(|k| c.bones[k]).or(layer_bone) }
        else { layer_bone }
    }).collect();
    let pwidth: Vec<f32> = points.iter().map(|p| f0(p.get("width"), 1.0) as f32).collect();
    let curves: Vec<Option<CurveGeo>> = m.get("curves").and_then(|v| v.as_array()).map(|a| a.iter().map(|cv| curve_geo(cv, &pos, lm.0[0] * lm.0[3] - lm.0[1] * lm.0[2] < 0.0)).collect()).unwrap_or_default();
    // منحنى مقصوص بموهو (start_percent/end_percent): الخط ينرسم بس بين النسبتين من طول المنحنى، والتعبئة تبقى كاملة.
    // نحسب القناع مرة وحدة لكل قطعة (بالحالة الأولى) حتى عدد النقاط ما يتغير ويا العظام الذكية
    let trims: Vec<Option<(f32, f32, Vec<f32>)>> = m.get("curves").and_then(|v| v.as_array()).map(|a| a.iter().zip(&curves).map(|(cv, g)| {
        let (t0, t1) = (f0(cv.get("start_percent"), 0.0) as f32, f0(cv.get("end_percent"), 1.0) as f32);
        let g = g.as_ref()?;
        if t0 <= 0.0 && t1 >= 1.0 { return None; }
        let n = if g.closed { g.pts.len() } else { g.pts.len() - 1 };
        let mut acc = vec![0.0f32];
        for i in 0..n {
            let l = segment(g, i, &pos, Some(24)).map(|x| x.2.windows(2).map(|w| (w[1].0 .0 - w[0].0 .0).hypot(w[1].0 .1 - w[0].0 .1)).sum::<f32>()).unwrap_or(0.0);
            acc.push(acc[i] + l);
        }
        Some((t0, t1, acc))
    }).collect()).unwrap_or_default();
    if rest { c.curves += curves.iter().flatten().count(); }
    let Some(shapes) = m.get("shapes").and_then(|v| v.as_array()) else { return out };
    // ترتيب رسم الأشكال: ترتيب الملف نفسه؛ shape_order تنقرا بس إذا الترتيب متحرك (anim_shape_order)،
    // وإلا هي قائمة قديمة ما يحدّثها موهو (وكانت تخلي الخط الأسود فوگ لون الذراع)
    let anim_order = m.get("anim_shape_order").and_then(|b| b.as_bool()).unwrap_or(false);
    let order: Vec<i64> = m.get("shape_order").filter(|_| anim_order).map(v0).and_then(|v| v.as_str()).map(|s| s.split('|').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let mut sorted: Vec<&Value> = shapes.iter().collect();
    if !order.is_empty() {
        sorted.sort_by_key(|sh| { let id = sh.get("id").and_then(|i| i.as_i64()).unwrap_or(0); order.iter().position(|&o| o == id).unwrap_or(usize::MAX) });
    }
    let h = c.im.doc.height as f32;
    let abs_w = m.get("abs_width").and_then(|b| b.as_bool()).unwrap_or(false);
    for sh in sorted {
        let st = sh.get("style");
        // النمط الموروث: بالاسم (ملفات قديمة) أو بالمعرّف (موهو 13 وما بعده)
        let inh = sh.get("inherited_style_name").and_then(|s| s.as_str()).filter(|n| !n.is_empty()).and_then(|n| styles.get(n))
            .or_else(|| sh.get("inherited_style_uuid").and_then(|s| s.as_str()).filter(|n| !n.is_empty()).and_then(|n| styles.get(n)));
        let pick = |own: Option<&Value>, def: &str, key: &str| -> Option<[f32; 4]> {
            if let Some(s) = inh { if s.get(def).and_then(|b| b.as_bool()).unwrap_or(false) { return color(s.get(key)); } }
            color(own.and_then(|s| s.get(key)))
        };
        let has_fill = sh.get("has_fill").and_then(|b| b.as_bool()).unwrap_or(false);
        let has_line = sh.get("has_outline").and_then(|b| b.as_bool()).unwrap_or(false);
        let fill = if has_fill { pick(st, "define_fill_color", "fill_color").map(argb) } else { None };
        let line = if has_line { pick(st, "define_line_col", "line_color") } else { None };
        let lw = inh.filter(|s| s.get("define_line_width").and_then(|b| b.as_bool()).unwrap_or(false)).and_then(|s| s.get("line_width"))
            .or_else(|| st.and_then(|s| s.get("line_width"))).map(|v| f0(Some(v), 0.0)).unwrap_or(0.0) as f32;
        // أنمي ستوديو القديم: سمك النقطة قيمة مطلقة (0.0055 = 4 بكسل) و-1 = سمك الشكل؛ نرجعها نسبة
        let (lw, own_w) = if abs_w {
            let base = if lw > 0.0 { lw } else { 1.0 / 180.0 };
            (base, Some(pwidth.iter().map(|w| if *w < 0.0 { lw / base } else { w / base }).collect::<Vec<f32>>()))
        } else { (lw, None) };
        let pwidth = own_w.as_ref().unwrap_or(&pwidth);
        let lw = lw * h * lscale;
        // قطع الشكل: (منحنى، قطعة)
        let Some(e) = sh.get("edges") else { continue };
        let ec: Vec<usize> = e.get("curve").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
        let es: Vec<usize> = e.get("segment").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64().map(|x| x as usize)).collect()).unwrap_or_default();
        let mut segs: Vec<(usize, usize, Vec<Samp>, bool, usize, usize)> = vec![];
        for (ci, si) in ec.iter().zip(&es) {
            let Some(Some(g)) = curves.get(*ci) else { continue };
            if let Some((a, b, pts)) = segment(g, *si, &pos, steps.get(&(*ci, *si)).copied()) {
                steps.entry((*ci, *si)).or_insert(pts.len() - 1);
                if let Some(Some((t0, t1, acc))) = trims.get(*ci) {
                    let (total, k) = (acc.last().copied().unwrap_or(0.0).max(1e-6), pts.len() - 1);
                    let mask = (0..=k).filter(|i| { let q = (acc[*si] + (acc[*si + 1] - acc[*si]) * *i as f32 / k as f32) / total; q >= *t0 && q <= *t1 }).fold(0usize, |m, i| m | 1 << i);
                    steps.entry((*ci + TRIM, *si)).or_insert(mask);
                }
                segs.push((a, b, pts, g.on[*si], *ci, *si));
            }
        }
        if segs.is_empty() { continue; }
        let trim_mask: Vec<Option<usize>> = segs.iter().map(|s| steps.get(&(s.4 + TRIM, s.5)).copied()).collect();
        let trim_of = |ci: usize, si: usize| segs.iter().position(|s| s.4 == ci && s.5 == si).and_then(|i| trim_mask[i]);
        // موهو يملّي بس الحلقات المسكّرة من حواف الشكل: الحواف المتدلية (طرفها ما يرجع لشي) ما تنملي.
        // نقصها (تقليم متكرر للنقاط الي إلها حافة وحدة) حتى ما تنسد الحلقة بخط مستقيم غلط (مثل الحافر الي صار مثلث كبير).
        let dangling: Vec<bool> = {
            let mut alive = vec![true; segs.len()];
            loop {
                let mut deg: HashMap<usize, usize> = HashMap::new();
                for (k, sg) in segs.iter().enumerate() { if alive[k] && sg.0 != sg.1 { *deg.entry(sg.0).or_default() += 1; *deg.entry(sg.1).or_default() += 1; } }
                let mut changed = false;
                for (k, sg) in segs.iter().enumerate() {
                    if alive[k] && sg.0 != sg.1 && (deg[&sg.0] < 2 || deg[&sg.1] < 2) { alive[k] = false; changed = true; }
                }
                if !changed { break; }
            }
            let any_alive = alive.iter().any(|&a| a);
            alive.iter().map(|&a| any_alive && !a).collect()
        };
        let prune = fill.is_some() && dangling.iter().any(|&d| d);
        // نسلسل القطع بحلقات مسكّرة (نقلب القطعة إذا لزم)
        let mut used = vec![false; segs.len()];
        // الحواف المتدلية تنرسم كخط بس (إذا إلها خط) وما تدخل بالتعبئة
        let mut dangle_runs: Vec<Vec<((f32, f32), Option<SkinW>, f32)>> = vec![];
        if prune {
            for (k, sg) in segs.iter().enumerate() {
                if !dangling[k] { continue; }
                used[k] = true;
                if !sg.3 { continue; }
                let run: Vec<_> = sg.2.iter().map(|(p, t, o)| (*p, skin_bez(pbone[sg.0], pbone[sg.1], *t, *o), pwidth[sg.0] + (pwidth[sg.1] - pwidth[sg.0]) * t)).collect();
                if run.len() > 1 { dangle_runs.push(run); }
            }
        }
        let mut loops: Vec<Vec<((f32, f32), Option<SkinW>, f32)>> = vec![];
        // هل الحلقة مسكّرة فعلاً؟ المنحنى المفتوح (خط بس) ما ينرسم إله ضلع راجع من آخره لأوله
        let mut loop_closed: Vec<bool> = vec![];
        let mut outline_runs: Vec<Vec<((f32, f32), Option<SkinW>, f32)>> = vec![];
        for start in 0..segs.len() {
            if used[start] { continue; }
            used[start] = true;
            let mut ring: Vec<((f32, f32), Option<SkinW>, f32)> = vec![];
            let mut run: Vec<((f32, f32), Option<SkinW>, f32)> = vec![];
            let push = |ring: &mut Vec<_>, run: &mut Vec<_>, runs: &mut Vec<Vec<_>>, sg: &(usize, usize, Vec<Samp>, bool, usize, usize), rev: bool| {
                let (a, b) = (sg.0, sg.1);
                let (mask, last) = (trim_of(sg.4, sg.5), sg.2.len() - 1);
                let it: Vec<Samp> = if rev { sg.2.iter().rev().cloned().collect() } else { sg.2.clone() };
                for (k, (p, t0, o)) in it.into_iter().enumerate() {
                    // t0 دايماً من a لـ b (حتى لو مقلوبة)، فالربط يبقى على نفس العظام
                    let t = t0;
                    let sk = skin_bez(pbone[a], pbone[b], t0, o);
                    let w = pwidth[a] + (pwidth[b] - pwidth[a]) * t;
                    if k > 0 || ring.is_empty() { ring.push((p, sk.clone(), w)); }
                    if mask.is_some_and(|m| m >> (if rev { last - k } else { k }) & 1 == 0) { if run.len() > 1 { runs.push(std::mem::take(run)); } else { run.clear(); } continue; }
                    if sg.3 { if k > 0 || run.is_empty() { run.push((p, sk, w)); } }
                }
                if !sg.3 && run.len() > 1 { runs.push(std::mem::take(run)); } else if !sg.3 { run.clear(); }
            };
            push(&mut ring, &mut run, &mut outline_runs, &segs[start], false);
            let first = segs[start].0;
            let mut end = segs[start].1;
            let mut guard = 0;
            while end != first && guard < 10_000 {
                guard += 1;
                let Some((j, rev)) = (0..segs.len()).filter(|&j| !used[j]).find_map(|j| if segs[j].0 == end { Some((j, false)) } else if segs[j].1 == end { Some((j, true)) } else { None }) else { break };
                used[j] = true;
                end = if rev { segs[j].0 } else { segs[j].1 };
                push(&mut ring, &mut run, &mut outline_runs, &segs[j], rev);
            }
            if run.len() > 1 { outline_runs.push(run); }
            if ring.len() > 2 { loops.push(ring); loop_closed.push(end == first); }
        }
        outline_runs.extend(dangle_runs);
        let width = lw.max(0.0);
        // سمك كل نقطة (موهو يخلي لكل نقطة سمك) → ضغط النقطة نسبة لأعرض نقطة بالخط.
        // فرشاة الحبر تحسب السمك 0.08 + 0.92 p²، فنعكسها حتى السمك يطلع نفس موهو بالضبط
        let press = |r: &[((f32, f32), Option<SkinW>, f32)], s: &mut Stroke| -> f32 {
            let mx = r.iter().map(|x| x.2).fold(0.0f32, f32::max).max(1e-3);
            for (pt, x) in s.points.iter_mut().zip(r) { let r = (x.2 / mx).clamp(0.0, 1.0); pt.p = ((r - 0.08) / 0.92).max(0.0).sqrt(); }
            mx
        };
        let all_on = segs.iter().all(|s| s.3) && trim_mask.iter().all(|m| m.is_none());
        // وضع الدمج بموهو: 2 = طرح (الشكل يثقب الأشكال الي جوّاه بنفس الطبقة، وما ينرسم هو نفسه)
        let combo = sh.get("combo_mode").and_then(|v| v.as_i64()).unwrap_or(0);
        if combo == 2 {
            let sid = sh.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            for (ri, ring) in loops.iter().enumerate() {
                let hole: Vec<(f32, f32)> = ring.iter().map(|r| r.0).collect();
                let key = (l as *const Value as usize, sid, ri);
                // موهو يطرح الفتحة من كل الأشكال الي تحتها بالطبقة، مو بس أعلى شكل
                let Some(base_line) = punch_hole(&mut out, ring, &hole, c, key, rest) else { continue };
                for j in 1..16usize {
                    let kj = (key.0, key.1, key.2 + j * 4096);
                    if punch_hole(&mut out, ring, &hole, c, kj, rest).is_none() { break; }
                }
                // حافة الفتحة (مثل خط الفم): موهو يرسمها بخط الشكل المثقوب نفسه (مثل حافة الهلال بلون القمر)
                let edge = match (base_line, line) {
                    (Some((col, w)), _) => Some((col, w)),
                    (None, Some(lc)) if width > 0.0 => Some((argb(lc), width)),
                    _ => None,
                };
                if let Some((ecol, ew)) = edge {
                    if ew > 0.0 {
                        let width = ew;
                        let id = c.im.doc.alloc();
                        let mut s = stroke(id, &hole, ecol, width, None, true, 1.0);
                        let mx = press(ring, &mut s); s.width = (width * mx).max(0.3);
                        s.skin = if ring.iter().all(|r| r.1.is_some()) { Some(ring.iter().map(|r| r.1.clone().unwrap()).collect()) } else { None };
                        out.push(s);
                    }
                }
            }
            continue;
        }
        // «إضافة» (combo 1): الشكل يندمج ويا الي تحته، فخطّه الداخلي ما ينرسم (التعبئة بس)
        let line = if combo == 1 && fill.is_some() { None } else { line };
        let first_new = out.len();
        // شكل بي أكثر من حلقة مسكّرة: الحلقة الي جوّا حلقة ثانية من نفس الشكل تصير ثقب (مثل جلد حول العين
        // والعين تبين من الفتحة). نوصل الثقب بالحلقة الخارجية بجسر صفري فتصير حلقة وحدة تنملي بقاعدة الالتفاف.
        let segs_rings = loops.clone();
        let mut edge_after: Vec<Stroke> = vec![];
        let mut merged_any = vec![false; loops.len()];
        let (loops, loop_closed) = if fill.is_some() && loops.len() >= 2 {
            let pts: Vec<Vec<(f32, f32)>> = loops.iter().map(|r| r.iter().map(|x| x.0).collect()).collect();
            let n = loops.len();
            let depth: Vec<usize> = (0..n).map(|i| if !loop_closed[i] || pts[i].len() < 3 { 0 } else {
                (0..n).filter(|&j| j != i && loop_closed[j] && pts[j].len() >= 3 && inside(pts[i][0], &pts[j]) && signed_area(&pts[j]).abs() > signed_area(&pts[i]).abs()).count()
            }).collect();
            let mut rings: Vec<Option<Vec<((f32, f32), Option<SkinW>, f32)>>> = loops.into_iter().map(Some).collect();
            let mut merged = vec![false; n];
            let sid = HOLE + sh.get("id").and_then(|v| v.as_i64()).unwrap_or(0).max(0) as usize;
            let known = steps.contains_key(&(sid, usize::MAX));
            for h in 0..n {
                if known {
                    let g = |k: usize| steps.get(&(sid, h * 4 + k)).copied();
                    let (Some(o), Some(oi), Some(hi), Some(rv)) = (g(0), g(1), g(2), g(3)) else { continue };
                    if o >= n || o == h || !rings[o].as_ref().is_some_and(|r| oi < r.len()) || !rings[h].as_ref().is_some_and(|r| hi < r.len()) { continue; }
                    let (mut hole, outer) = (rings[h].take().unwrap(), rings[o].take().unwrap());
                    if rv == 1 { hole.reverse(); }
                    // الثقب انقلب بهاي الحالة وأبوه لا (عجلة انلفت): نعكسه من نفس نقطة الجسر حتى يبقى ثقب
                    let area = |r: &[((f32, f32), Option<SkinW>, f32)]| signed_area(&r.iter().map(|x| x.0).collect::<Vec<_>>());
                    let hi = if (area(&hole) > 0.0) == (signed_area(&pts[o]) > 0.0) { hole.reverse(); hole.len() - 1 - hi } else { hi };
                    rings[o] = Some([&outer[..=oi], &hole[hi..], &hole[..=hi], &outer[oi..]].concat());
                    merged[o] = true; merged[h] = true;
                    continue;
                }
                if depth[h] % 2 == 0 || !loop_closed[h] { continue; }
                // أصغر حلقة خارجية (عمق زوجي) تحتوي الثقب
                let Some(o) = (0..n).filter(|&j| j != h && depth[j] % 2 == 0 && loop_closed[j] && pts[j].len() >= 3 && inside(pts[h][0], &pts[j]))
                    .min_by(|&a, &b| signed_area(&pts[a]).abs().fcmp(&signed_area(&pts[b]).abs())) else { continue };
                let (Some(mut hole), Some(outer)) = (rings[h].take(), rings[o].take()) else { continue };
                let hp: Vec<(f32, f32)> = hole.iter().map(|x| x.0).collect();
                let op: Vec<(f32, f32)> = outer.iter().map(|x| x.0).collect();
                let rv = (signed_area(&hp) > 0.0) == (signed_area(&op) > 0.0);
                if rv { hole.reverse(); }
                // أقرب نقطتين بين الحلقتين للجسر
                let mut best = (0usize, 0usize, f32::MAX);
                for (oi, a) in outer.iter().enumerate() { for (hi, b) in hole.iter().enumerate() {
                    let d = (a.0 .0 - b.0 .0).powi(2) + (a.0 .1 - b.0 .1).powi(2);
                    if d < best.2 { best = (oi, hi, d); }
                } }
                let (oi, hi, _) = best;
                for (k, v) in [o, oi, hi, rv as usize].into_iter().enumerate() { steps.insert((sid, h * 4 + k), v); }
                let mut m = outer[..=oi].to_vec();
                m.extend_from_slice(&hole[hi..]);
                m.extend_from_slice(&hole[..=hi]);
                m.extend_from_slice(&outer[oi..]);
                rings[o] = Some(m);
                merged[o] = true;
                merged[h] = true;
            }
            steps.insert((sid, usize::MAX), 1);
            let mut nl = vec![]; let mut nc = vec![]; let mut nm = vec![];
            for (i, r) in rings.into_iter().enumerate() { if let Some(r) = r { nl.push(r); nc.push(loop_closed[i]); nm.push(merged[i]); } }
            // خطوط حواف الحلقات المدموجة تنرسم لوحدها (حتى الجسر ما يبين)
            if let (Some(lc), true) = (line, all_on && width > 0.0) {
                for i in 0..n { if merged[i] {
                    let id = c.im.doc.alloc();
                    let ring = &pts[i];
                    let src = &segs_rings[i];
                    let mut st = stroke(id, ring, argb(lc), width, None, true, 1.0);
                    let mx = press(src, &mut st); st.width = (width * mx).max(0.3);
                    st.skin = if src.iter().all(|r| r.1.is_some()) { Some(src.iter().map(|r| r.1.clone().unwrap()).collect()) } else { None };
                    edge_after.push(st);
                } }
            }
            merged_any = nm;
            (nl, nc)
        } else { (loops, loop_closed) };
        for (li, ring) in loops.iter().enumerate() {
            if fill.is_none() && !(line.is_some() && all_on) { continue; }
            let closed = loop_closed[li];
            if !closed && line.is_some() && all_on && width > 0.0 {
                // خط مفتوح: نرسمه مفتوح، والتعبئة (إذا موجودة) بدون حافة
                let id = c.im.doc.alloc();
                let pts: Vec<(f32, f32)> = ring.iter().map(|r| r.0).collect();
                let mut s = stroke(id, &pts, argb(line.unwrap()), width, None, false, 1.0);
                let mx = press(ring, &mut s); s.width = (width * mx).max(0.3);
                s.skin = if ring.iter().all(|r| r.1.is_some()) { Some(ring.iter().map(|r| r.1.clone().unwrap()).collect()) } else { None };
                out.push(s);
                if fill.is_none() { if rest { c.shapes += 1; } continue; }
            }
            let id = c.im.doc.alloc();
            let pts: Vec<(f32, f32)> = ring.iter().map(|r| r.0).collect();
            let (col, w) = match (line, all_on && closed && !merged_any[li]) { (Some(lc), true) => (argb(lc), width), _ => (fill.unwrap_or(0xFF000000), 0.0) };
            let mut s = stroke(id, &pts, col, w, fill, true, 1.0);
            if w > 0.0 { let mx = press(ring, &mut s); s.width = (w * mx).max(0.3); }
            // حافة مخفية = غالباً ملاصقة لجزء ثاني من نفس الجسم: بدون شعرة تسدها يبين خط فاتح بين الجزئين
            if w <= 0.0 && !all_on && closed && fill.is_some_and(|f| f >> 24 == 0xFF) { seams.push(id); }
            s.skin = if ring.iter().all(|r| r.1.is_some()) { Some(ring.iter().map(|r| r.1.clone().unwrap()).collect()) } else { None };
            out.push(s);
            if rest { c.shapes += 1; }
        }
        out.append(&mut edge_after);
        if let (Some(lc), false) = (line, all_on) {
            for run in outline_runs {
                let id = c.im.doc.alloc();
                let pts: Vec<(f32, f32)> = run.iter().map(|r| r.0).collect();
                let mut s = stroke(id, &pts, argb(lc), width, None, false, 1.0);
                let mx = press(&run, &mut s); s.width = (width * mx).max(0.3);
                s.skin = if run.iter().all(|r| r.1.is_some()) { Some(run.iter().map(|r| r.1.clone().unwrap()).collect()) } else { None };
                out.push(s);
            }
        }
        if st.and_then(|s| s.get("line_caps")).and_then(|v| v.as_i64()) == Some(0) { for s in &mut out[first_new..] { s.flat_caps = true; } }
        // تأثيرات التعبئة: تدرج بمقابض موهو، حافة ناعمة، تظليل داخلي
        if fill.is_some() {
            let fx = inh.filter(|s| s.get("define_fill_color").and_then(|b| b.as_bool()).unwrap_or(false) && ["fill_style", "fill_style2"].iter().any(|k| s.pointer(&format!("/{k}/type")).is_some())).or(st);
            let mut gr = None; let mut shade = crate::model::Shade::default();
            let px = h * lscale;
            for f in ["fill_style", "fill_style2"].iter().filter_map(|k| fx.and_then(|s| s.get(k))) {
                match f.get("type").and_then(|t| t.as_str()).unwrap_or("") {
                    "SS_Soft" => shade.soft = shade.soft.max(f0(f.get("blur_radius"), 0.0) as f32 * px),
                    "SS_Shaded" => {
                        let (an, of) = (f0(f.get("angle"), 0.0), f0(f.get("offset"), 0.0));
                        let o = c.px(lm.apply(0.0, 0.0).0, lm.apply(0.0, 0.0).1);
                        // الإزاحة نسبة من كل ارتفاع المشهد (الوحدة بموهو نص الارتفاع)
                        let (ex, ey) = lm.apply(an.cos() * of * 2.0, an.sin() * of * 2.0); let e = c.px(ex, ey);
                        shade.dx = e.0 - o.0; shade.dy = e.1 - o.1; shade.blur = f0(f.get("blur"), 0.0) as f32 * px;
                        shade.color = color(f.get("color")).map(argb).filter(|c| c >> 24 > 0).unwrap_or(0);
                    }
                    "SS_Gradient2" => gr = moho_gradient(f, sh, points, &segs.iter().flat_map(|s| [s.0, s.1]).collect::<Vec<_>>(), &|x, y| { let (x, y) = lm.apply(x, y); c.px(x, y) }),
                    _ => {}
                }
            }
            for s in out[first_new..].iter_mut().filter(|s| s.fill.is_some()) {
                if let Some((c0, g)) = gr { s.fill = Some(c0); s.gradient = Some(g); }
                if shade.soft >= 0.5 || shade.color != 0 { s.shade = Some(shade); }
            }
            // شعرة سد الفراغات تكون بلون التعبئة المسطح، فما تنفع ويا التدرج أو الحافة الناعمة
            if gr.is_some() || shade.soft >= 0.5 { seams.retain(|id| !out[first_new..].iter().any(|s| s.id == *id)); }
        }
        if combo == 3 && rest { for s in &out[first_new..] { c.inter.insert(s.id); } }
    }
    for s in out.iter_mut().filter(|s| s.width <= 0.0 && seams.contains(&s.id)) { s.width = 1.4; if let Some(f) = s.fill { s.color = f; } }
    if rest { attach_joints(&mut out, &curves, &pos, &pbone, &steps); }
    out
}

/// يعرف كل نقطة مرسومة من أي قطعة منحني إجت (الموقع نفسه بالضبط) ويسجل مفاصل الخط الي جيرانها على عظام ثانية.
fn attach_joints(out: &mut [Stroke], curves: &[Option<CurveGeo>], pos: &[(f32, f32)], pbone: &[Option<Id>], steps: &Steps) {
    let mut js: Vec<Joint> = vec![];
    let mut near: HashMap<(u32, u32), Vec<(usize, f32, f32)>> = HashMap::new();
    for (ci, g) in curves.iter().enumerate() {
        let Some(g) = g else { continue };
        let n = g.pts.len();
        for i in 0..n {
            if !g.closed && (i == 0 || i + 1 == n) { continue; }
            let (pi, ni) = ((i + n - 1) % n, (i + 1) % n);
            let (p, a, b) = (g.pts[i], g.pts[pi], g.pts[ni]);
            let (Some(bp), Some(ba), Some(bb)) = (pbone[p], pbone[a], pbone[b]) else { continue };
            if bp == ba && bp == bb { continue; }
            let v = |q: (f32, f32)| [q.0, q.1];
            let id = js.len();
            js.push(Joint { p: v(pos[p]), b: bp, prev: v(pos[a]), pb: ba, next: v(pos[b]), nb: bb,
                hin: [g.h_in[i].0 - pos[p].0, g.h_in[i].1 - pos[p].1], hout: [g.h_out[i].0 - pos[p].0, g.h_out[i].1 - pos[p].1], at: vec![] });
            for (seg_i, outgoing) in [(i, true), (pi, false)] {
                let Some(st) = steps.get(&(ci, seg_i)) else { continue };
                let Some((_, _, sm)) = segment(g, seg_i, pos, Some(*st)) else { continue };
                for (q, t, _) in sm.iter().take(sm.len() - 1).skip(1) {
                    let u = 1.0 - t;
                    let w = if outgoing { (0.0, 3.0 * u * u * t) } else { (3.0 * u * t * t, 0.0) };
                    near.entry((q.0.to_bits(), q.1.to_bits())).or_default().push((id, w.0, w.1));
                }
            }
        }
    }
    if js.is_empty() { return; }
    for s in out.iter_mut() {
        if s.skin.is_none() { continue; }
        let mut at: std::collections::BTreeMap<usize, Vec<(u32, f32, f32)>> = Default::default();
        for (i, p) in s.points.iter().enumerate() {
            for (j, wi, wo) in near.get(&(p.x.to_bits(), p.y.to_bits())).into_iter().flatten() { at.entry(*j).or_default().push((i as u32, *wi, *wo)); }
        }
        if at.is_empty() { continue; }
        s.joints = Some(Box::new(Joints { n: s.points.len() as u32, list: at.into_iter().map(|(j, at)| Joint { at, ..js[j].clone() }).collect(), round: false }));
    }
}

fn signed_area(p: &[(f32, f32)]) -> f32 {
    let n = p.len();
    (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>() * 0.5
}
fn inside(p: (f32, f32), poly: &[(f32, f32)]) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1 + 1e-12) + a.0 { c = !c; }
        j = i;
    }
    c
}

/// يثقب أعلى تعبئة سابقة بنفس الطبقة تحتوي مركز الفتحة: نضيف الفتحة كحلقة معكوسة موصولة بجسر صفري
/// (تنرسم فتحة بقاعدتي التعبئة). إذا التعبئة إلها خط، الخط ينفصل بضربة خاصة حتى ما ينرسم الجسر.
/// يثقب الشكل الي تحت الفتحة. يرجّع None إذا ما لكى شكل، أو خط الشكل الأساسي (لونه وسمكه) إذا إله خط.
fn punch_hole(out: &mut Vec<Stroke>, ring: &[((f32, f32), Option<SkinW>, f32)], hole: &[(f32, f32)], c: &mut Ctx, key: (usize, i64, usize), rest: bool) -> Option<Option<(u32, f32)>> {
    // الحلقة أحياناً تعيد أول نقطة بآخرها: نشيلها حتى ما تنحذف كنقطة مكررة بعدين وتختلف الفهارس
    let mut hn = hole.len();
    while hn > 3 && (hole[hn - 1].0 - hole[0].0).abs() < 1e-3 && (hole[hn - 1].1 - hole[0].1).abs() < 1e-3 { hn -= 1; }
    let hole = &hole[..hn];
    if hole.len() < 3 { return None; }
    let fixed = if rest { None } else { match c.holes.get(&key) { Some(v) => Some(*v), None => return None } };
    let k = match fixed {
        Some(f) if f.0 < out.len() && out[f.0].fill.is_some() => f.0,
        Some(_) => return None,
        None => {
            let cen = (hole.iter().map(|p| p.0).sum::<f32>() / hole.len() as f32, hole.iter().map(|p| p.1).sum::<f32>() / hole.len() as f32);
            let Some(k) = (0..out.len()).rev().find(|&k| {
                let s = &out[k];
                s.fill.is_some() && s.closed && s.points.len() > 2 && inside(cen, &s.points.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>())
            }) else { return None };
            k
        }
    };
    let base_line = if out[k].width > 0.0 { Some((out[k].color, out[k].width)) } else { None };
    if out[k].width > 0.0 {
        // نفصل الخط عن التعبئة
        let mut ol = out[k].clone();
        ol.id = c.im.doc.alloc();
        ol.fill = None;
        out[k].width = 0.0;
        out[k].color = out[k].fill.unwrap_or(out[k].color);
        out.insert(k + 1, ol);
    }
    let base: Vec<(f32, f32)> = out[k].points.iter().map(|p| (p.x, p.y)).collect();
    let mut rev = (signed_area(&base) > 0.0) == (signed_area(hole) > 0.0);
    // أقصر جسر بين الحلقتين (أقرب زوج نقاط) حتى ما يعبر الجسر الفتحة
    let d2 = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    let (mut bi, mut hi, mut best) = (0usize, 0usize, f32::MAX);
    for (i, &bpnt) in base.iter().enumerate() {
        for (j, &hp) in hole.iter().enumerate() {
            let d = d2(bpnt, hp);
            if d < best { best = d; bi = i; hi = j; }
        }
    }
    if let Some(f) = fixed { if f.1 < base.len() && f.2 < hole.len() { bi = f.1; hi = f.2; rev = f.3; } }
    c.holes.insert(key, (k, bi, hi, rev));
    let n = hole.len();
    let idx: Vec<usize> = if rev { (0..n).map(|t| (hi + n - t) % n).collect() } else { (0..n).map(|t| (hi + t) % n).collect() };
    let h0 = hole[idx[0]];
    let s = &mut out[k];
    let bp = s.points[bi];
    let bskin = s.skin.as_ref().map(|v| v[bi].clone());
    let mut ins_p: Vec<Pt> = idx.iter().map(|&i| Pt { x: hole[i].0, y: hole[i].1, p: 1.0 }).collect();
    ins_p.push(Pt { x: h0.0, y: h0.1, p: 1.0 });
    ins_p.push(bp);
    let ok_skin = ring.iter().all(|r| r.1.is_some());
    s.points.splice(bi + 1..bi + 1, ins_p);
    // ربط نقاط الفتحة: ربطها الخاص، وإذا ما إلها ربط تاخذ ربط نقطة الجسر بالأساس (ما نشيل ربط الشكل كله)
    if let (Some(sk), Some(b)) = (&mut s.skin, bskin) {
        let get = |i: usize| if ok_skin { ring[i].1.clone().unwrap() } else { ring.get(i).and_then(|r| r.1.clone()).unwrap_or(b.clone()) };
        let mut ins: Vec<SkinW> = idx.iter().map(|&i| get(i)).collect();
        ins.push(get(idx[0]));
        ins.push(b);
        sk.splice(bi + 1..bi + 1, ins);
    }
    Some(base_line)
}

/// اسم الخيار الظاهر بطبقة التبديل بكل إطار (الخط الزمني بس).
fn switch_sel(l: &Value, c: &Ctx) -> Vec<String> {
    let Some(sk) = l.get("switch_keys") else { return vec![String::new(); c.frames as usize] };
    (0..c.frames as usize).map(|r| sample_str(sk, (c.frame_of + r as i64) as f64)).collect()
}
/// ظهور الطبقة بكل إطار (الخط الزمني بس؛ أثر العظام الذكية حي).
fn layer_vis(l: &Value, c: &Ctx) -> Vec<bool> {
    let base = l.get("visible").and_then(|b| b.as_bool()).unwrap_or(true);
    let ch = l.pointer("/layer_effects/visibility");
    (0..c.frames as usize).map(|r| {
        let Some(ch) = ch else { return base };
        base && sample(ch, (c.frame_of + r as i64) as f64).first().map(|x| *x > 0.5).unwrap_or(true)
    }).collect()
}
/// العظام الذكية الي تغيّر ترتيب طبقات مجموعة (layer_ordering = معرّفات الأبناء من الأسفل للأعلى).
fn smart_order(c: &mut Ctx, l: &Value, ranges: &[(String, usize, usize)]) {
    let Some(ch) = l.get("layer_ordering") else { return };
    let Some(start) = ranges.first().map(|r| r.1) else { return };
    for (an, si) in c.smart.clone() {
        let Some(p) = action(ch, &an) else { continue };
        let ids: Vec<Id> = c.im.doc.layers.iter().map(|x| x.id).collect();
        for s in c.im.doc.smart_bones[si].samples.iter_mut() {
            let order = sample_str(p, s.t as f64);
            let mut seq: Vec<usize> = order.split('|').filter_map(|u| ranges.iter().position(|r| !u.is_empty() && r.0 == u)).collect();
            if seq.is_empty() { continue; }
            for k in 0..ranges.len() { if !seq.contains(&k) { seq.push(k); } }
            let mut at = start;
            for k in seq {
                let (_, b0, b1) = ranges[k];
                for li in b0..b1 { let dz = at as f32 + (li - b0) as f32 - li as f32; if dz != 0.0 { s.z.push((ids[li], dz)); } }
                at += b1 - b0;
            }
        }
    }
}

/// ظل الطبقة وتحديدها بموهو (layer_shadow / layer_outline): خيال المجموعة كلها كقطعة وحدة.
fn group_backs(c: &mut Ctx, l: &Value, ids: &[Id]) {
    if ids.is_empty() { return; }
    // وحدة موهو نص ارتفاع المشهد (انقاس من ظل القبعة بفيديو موهو)
    let h = c.im.doc.height as f32 / 2.0;
    let on = |v: &Value| match v { Value::Bool(b) => *b, _ => v.get("val").and_then(|x| x.get(0)).and_then(|x| x.as_bool()).unwrap_or(false) };
    let num = |b: &Value, k: &str| -> f32 {
        let Some(v) = b.get(k) else { return 0.0 };
        v.as_f64().or_else(|| v.get("val").and_then(|x| x.get(0)).and_then(|x| x.as_f64())).unwrap_or(0.0) as f32
    };
    let col = |b: &Value| -> u32 {
        let Some(k) = b.get("color") else { return 0xFF00_0000 };
        let k = k.get("val").and_then(|x| x.get(0)).unwrap_or(k);
        let ch = |n: &str| (k.get(n).and_then(|x| x.as_f64()).unwrap_or(if n == "a" { 1.0 } else { 0.0 }).clamp(0.0, 1.0) * 255.0).round() as u32;
        ch("a") << 24 | ch("r") << 16 | ch("g") << 8 | ch("b")
    };
    let mut add = |dx: f32, dy: f32, blur: f32, grow: f32, color: u32| {
        c.im.doc.backs.push(GroupBack { layers: ids.to_vec(), dx, dy, blur, grow, color });
    };
    if let Some(b) = l.get("layer_shadow").filter(|b| b.get("on").map_or(false, on)) {
        let (a, r) = (num(b, "angle"), num(b, "offset") * h);
        add(r * a.cos(), -r * a.sin(), num(b, "blur") * h, (num(b, "expansion") * h).max(0.0), col(b));
    }
    if let Some(b) = l.get("layer_outline").filter(|b| b.get("on").map_or(false, on)) {
        add(0.0, 0.0, 0.0, num(b, "width") * h, col(b));
    }
}

/// أثر العظام الذكية على ظهور طبقة (أو مجموعة) → حالات ظهور للطبقات المرسومة تحتها.
fn smart_vis(c: &mut Ctx, l: &Value, ids: &[Id]) {
    if let Some(ch) = l.pointer("/layer_effects/alpha") {
        let a0 = sample(ch, c.frame_of as f64).first().copied().unwrap_or(1.0) as f32;
        for (an, si) in c.smart.clone() {
            let Some(p) = action(ch, &an) else { continue };
            let base = sample(p, 0.0).first().copied().unwrap_or(1.0);
            let ks: Vec<(f32, f32)> = c.im.doc.smart_bones[si].samples.iter().map(|s| (s.t, (sample(p, s.t as f64).first().copied().unwrap_or(1.0) - base) as f32)).collect();
            if ks.iter().all(|k| k.1.abs() < 1e-3) { continue; }
            for id in ids {
                // شفافية الآباء والأبناء الثابتة تبقى مضروبة
                let k = c.im.doc.layer(*id).map_or(1.0, |l| if a0 > 1e-3 { l.opacity / a0 } else { 1.0 });
                let v = crate::smart::thin(ks.iter().map(|q| (q.0, q.1 * k)).collect(), |a, b, m, u| (a + (b - a) * u - m).abs() < 0.004);
                c.im.doc.smart_bones[si].alpha.push((*id, v));
            }
        }
    }
    let Some(ch) = l.pointer("/layer_effects/visibility") else { return };
    for (an, si) in c.smart.clone() {
        let Some(p) = action(ch, &an) else { continue };
        for s in c.im.doc.smart_bones[si].samples.iter_mut() {
            let v = sample(p, s.t as f64).first().map(|x| *x > 0.5).unwrap_or(true);
            for id in ids { s.vis.push((*id, v)); }
        }
    }
}
/// شفافية الطبقة بكل إطار: alpha الطبقة × alpha كل آبائها.
fn layer_alpha(l: &Value, chain: &[&Value], c: &Ctx) -> Vec<f32> {
    let chs: Vec<&Value> = chain.iter().copied().chain(std::iter::once(l)).filter_map(|x| x.pointer("/layer_effects/alpha")).collect();
    (0..c.frames as usize).map(|r| {
        let f = (c.frame_of + r as i64) as f64;
        chs.iter().map(|ch| sample(ch, f).first().copied().unwrap_or(1.0)).product::<f64>().clamp(0.0, 1.0) as f32
    }).collect()
}
/// مسار الشفافية: الظهور (0/1) × الشفافية؛ بدون مسار إذا ثابتة.
fn opacity_track(c: &mut Ctx, id: Id, vis: &[bool], alpha: &[f32]) {
    let val: Vec<f32> = vis.iter().zip(alpha.iter().chain(std::iter::repeat(&1.0))).map(|(v, a)| if *v { *a } else { 0.0 }).collect();
    let Some(&v0) = val.first() else { return };
    if val.iter().all(|v| (v - v0).abs() < 1e-4) && vis.iter().all(|v| *v) { return; }
    let mut keys = vec![];
    for (r, v) in val.iter().enumerate() {
        let changed_vis = r > 0 && vis[r - 1] != vis[r];
        if r == 0 || changed_vis || (val[r - 1] - v).abs() > 1e-4 || (r + 1 < val.len() && (val[r + 1] - v).abs() > 1e-4) {
            keys.push(key(r as f32, *v, if changed_vis || !vis[r] { Interp::Step } else { Interp::Linear }));
        }
    }
    c.im.doc.tracks.push(Track { target: Target::Layer(id), channel: Channel::Opacity, keys });
}
#[allow(dead_code)]
fn vis_track(c: &mut Ctx, id: Id, vis: &[bool]) {
    if vis.iter().all(|v| *v) { return; }
    let mut keys = vec![];
    for (r, v) in vis.iter().enumerate() {
        if r == 0 || vis[r - 1] != *v { keys.push(key(r as f32, if *v { 1.0 } else { 0.0 }, Interp::Step)); }
    }
    c.im.doc.tracks.push(Track { target: Target::Layer(id), channel: Channel::Opacity, keys });
}

/// وحدة من العظمتين فوگ الثانية بالشجرة.
fn related(doc: &crate::model::Document, a: Id, b: Id) -> bool {
    let up = |mut x: Id, y: Id| { for _ in 0..doc.bones.len() { if x == y { return true; } match doc.bone_index(x).and_then(|i| doc.bones[i].parent) { Some(p) => x = p, None => return false } } false };
    up(a, b) || up(b, a)
}

fn layers<'a>(c: &mut Ctx, ls: &'a [Value], group: Option<String>, parent_bone: Option<Id>, styles: &HashMap<String, Value>, pvis: Option<Vec<bool>>, chain: &[&'a Value]) {
    for l in ls {
        let ty = l.get("type").and_then(|t| t.as_str()).unwrap_or("");
        let name = l.get("name").and_then(|n| n.as_str()).unwrap_or("طبقة").to_string();
        if l.get("edit_only").and_then(|b| b.as_bool()).unwrap_or(false) { continue; }
        let own = layer_vis(l, c);
        let vis: Vec<bool> = match &pvis { Some(p) => own.iter().zip(p).map(|(a, b)| *a && *b).collect(), None => own };
        // الطبقة المربوطة بعظمة كلها تتبعها
        let pb = l.get("parent_bone").and_then(|v| v.as_i64()).unwrap_or(-1);
        let lbone = if pb >= 0 && (pb as usize) < c.bcount { Some(c.bones[c.bbase + pb as usize]) } else { parent_bone };
        // المجموعة مربوطة بعظمة (حذاء على القدم) والطبقة الي بداخلها عليها رقم عظمة ثانية ما إلها علاقة بيها (الحنج): رقم قديم باقي من النسخ،
        // والطبقة تمشي ويا مجموعتها. إذا العظمة بنت عظمة المجموعة أو فوگها (ساعد بمجموعة ذراع) يبقى رقم الطبقة
        let lbone = match (lbone, parent_bone) {
            (Some(own), Some(grp)) if own != grp && c.bones[c.bbase..c.bbase + c.bcount].contains(&grp) && !related(&c.im.doc, own, grp) => Some(grp),
            _ => lbone,
        };
        let path = match &group { Some(g) => format!("{g}/{name}"), None => name.clone() };
        match ty {
            "MeshLayer" => {
                let id = c.im.doc.alloc();
                let mut layer = Layer::new_draw(id, &name);
                layer.visible = true;
                layer.group = group.clone();
                let mut steps = Steps::new();
                let strokes = mesh_layer(c, l, lbone, styles, true, chain, &mut steps);
                if strokes.is_empty() { continue; }
                // العظام الذكية الي تغيّر شكل نقاط هاي الطبقة: إزاحة كل نقطة مرسومة بكل حالة
                for an in shape_actions(l, chain) {
                    let Some(si) = c.smart.iter().rfind(|x| x.0 == an).map(|x| x.1) else { continue };
                    let ts: Vec<f32> = c.im.doc.smart_bones[si].samples.iter().map(|s| s.t).collect();
                    let per: Vec<Vec<Stroke>> = ts.iter().map(|&t| {
                        let mut st = steps.clone();
                        with_act(&an, t as f64, || mesh_layer(c, l, lbone, styles, false, chain, &mut st))
                    }).collect();
                    for (k, s0) in strokes.iter().enumerate() {
                        // الألوان الي تتغير بنفس الحركة (ليل ونهار)
                        let base = s0.paint();
                        let cols: Vec<(f32, Vec<u32>)> = ts.iter().zip(&per).filter_map(|(t, v)| Some((*t, v.get(k)?.paint()))).collect();
                        if cols.len() == ts.len() && cols.iter().all(|c| c.1.len() == base.len()) && cols.iter().any(|c| c.1 != base) {
                            c.im.doc.smart_bones[si].paint.push((s0.id, crate::smart::thin_paint(cols)));
                        }
                        // مقبض التدرج يتحرك (السما تظلم بتحريك التدرج مو بتغيير ألوانه)
                        let gl = |s: &Stroke| s.gradient.and_then(|g| g.line);
                        if let Some(g0) = gl(s0) {
                            let ls: Vec<(f32, [f32; 4])> = ts.iter().zip(&per).filter_map(|(t, v)| Some((*t, gl(v.get(k)?)?))).collect();
                            if ls.len() == ts.len() && ls.iter().any(|q| (0..4).any(|i| (q.1[i] - g0[i]).abs() > 0.05)) {
                                c.im.doc.smart_bones[si].grad.push((s0.id, crate::smart::thin(ls, |a, b, m, u| (0..4).all(|i| (a[i] + (b[i] - a[i]) * u - m[i]).abs() < 0.25))));
                            }
                        }
                        let ds: Vec<Option<Vec<[f32; 2]>>> = per.iter().map(|v| v.get(k).filter(|s| s.points.len() == s0.points.len())
                            .map(|s| s.points.iter().zip(&s0.points).map(|(p, q)| [p.x - q.x, p.y - q.y]).collect())).collect();
                        if ds.iter().any(|d| d.is_none()) { continue; }
                        if ds.iter().flatten().all(|d| d.iter().all(|p| p[0].abs() < 0.01 && p[1].abs() < 0.01)) { continue; }
                        for (smp, d) in c.im.doc.smart_bones[si].samples.iter_mut().zip(ds) { smp.points.push((s0.id, d.unwrap())); }
                        c.cells += 1;
                    }
                }
                // أشكال التقاطع تروح لطبقة فوقها مقصوصة على رسم هاي الطبقة
                let (inter, strokes): (Vec<Stroke>, Vec<Stroke>) = strokes.into_iter().partition(|s| c.inter.contains(&s.id));
                // تحريك النقاط على الخط الزمني: كل إطار يتغير بي الشكل يصير خلية رسم بشكله بذاك الإطار
                let pts_anim = l.pointer("/mesh/points").and_then(|p| p.as_array()).map_or(false, |ps| ps.iter().any(|p| p.get("position").map_or(false, animated)));
                let mut strokes = strokes;
                if pts_anim {
                    // أول إطار بالحركة (مو إطار الإعداد): إذا النقاط بيه بمكان ثاني، نحرك نقاط الرسم نفسه (حتى تبقى أرقام الضربات للعظام الذكية)
                    let mut st = steps.clone();
                    let t0 = c.frame_of as f64;
                    let now: Vec<Stroke> = with_time(t0, || mesh_layer(c, l, lbone, styles, false, chain, &mut st)).into_iter().filter(|s| !c.inter.contains(&s.id)).collect();
                    if now.len() == strokes.len() && now.iter().zip(&strokes).all(|(a, b)| a.points.len() == b.points.len()) {
                        for (a, b) in strokes.iter_mut().zip(&now) { for (p, q) in a.points.iter_mut().zip(&b.points) { p.x = q.x; p.y = q.y; } a.skin = b.skin.clone(); }
                    }
                }
                if pts_anim && c.frames > 1 {
                    let mut prev: Vec<Vec<(f32, f32)>> = strokes.iter().map(|s| s.points.iter().map(|p| (p.x, p.y)).collect()).collect();
                    for r in 1..c.frames {
                        let mut st = steps.clone();
                        let t = (c.frame_of + r as i64) as f64;
                        let now: Vec<Stroke> = with_time(t, || mesh_layer(c, l, lbone, styles, false, chain, &mut st)).into_iter().filter(|s| !c.inter.contains(&s.id)).collect();
                        let pts: Vec<Vec<(f32, f32)>> = now.iter().map(|s| s.points.iter().map(|p| (p.x, p.y)).collect()).collect();
                        let same = pts.len() == prev.len() && pts.iter().zip(&prev).all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(|(p, q)| (p.0 - q.0).abs() < 0.05 && (p.1 - q.1).abs() < 0.05));
                        if same { continue; }
                        prev = pts;
                        layer.cells.push(Cell { frame: r, strokes: now });
                        c.cells += 1;
                    }
                }
                // النقاط المتحركة صارت خلايا، ولكل خلية ضربات بأرقام جديدة: العظمة الذكية لازم تنطبق عليها هم
                // حد للذاكرة: ملف ثقيل (خلايا × حالات × نقاط كثيرة) يبقى مثل قبل (الحركة الذكية على أول خلية)
                let weight: usize = c.im.doc.smart_bones.iter().map(|sb| sb.samples.iter().map(|s| s.points.iter().filter(|p| strokes.iter().any(|x| x.id == p.0)).map(|p| p.1.len()).sum::<usize>()).sum::<usize>()).sum::<usize>() * layer.cells.len().saturating_sub(1);
                for sb in c.im.doc.smart_bones.iter_mut().filter(|_| weight < 300_000) {
                    for smp in sb.samples.iter_mut() {
                        let mut extra = Vec::new();
                        for (k, s0) in strokes.iter().enumerate() {
                            let Some((_, off)) = smp.points.iter().find(|x| x.0 == s0.id) else { continue };
                            extra.extend(layer.cells.iter().skip(1).filter_map(|cell| cell.strokes.get(k)).filter(|s| s.points.len() == off.len()).map(|s| (s.id, off.clone())));
                        }
                        smp.points.extend(extra);
                    }
                }
                layer.cells[0].strokes = strokes;
                // شفافية الطبقة بموهو (layer_effects/alpha) مضروبة بشفافية كل المجاميع الي فوقها
                let alpha = layer_alpha(l, chain, c);
                layer.mask_no_lines = l.get("exclude_lines_from_mask").and_then(|b| b.as_bool()).unwrap_or(false);
                if l.get("mask_expansion").and_then(|b| b.as_bool()).unwrap_or(false) { layer.mask_grow = 1.0; }
                layer.opacity = alpha.first().copied().unwrap_or(1.0);
                // نوع الدمج بموهو (الأكيدة بس): 1 ضرب، 2 شاشة (مثل توهج القمر)، 3 تراكب
                layer.blend = match l.get("blend_mode").and_then(|b| b.as_i64()).unwrap_or(0) {
                    1 => Blend::Multiply, 2 => Blend::Screen, 3 => Blend::Overlay, _ => Blend::Normal,
                };
                let inter_layer = if inter.is_empty() { None } else {
                    let id2 = c.im.doc.alloc();
                    let mut l2 = Layer::new_draw(id2, &format!("{name} (تقاطع)"));
                    l2.group = layer.group.clone();
                    l2.opacity = layer.opacity;
                    l2.blend = layer.blend;
                    l2.clip = Some(id);
                    l2.cells[0].strokes = inter;
                    Some(l2)
                };
                c.im.doc.layers.push(layer);
                if let Some(u) = l.get("uuid").and_then(|u| u.as_str()) { c.by_uuid.insert(u.to_string(), id); }
                opacity_track(c, id, &vis, &alpha);
                group_backs(c, l, &[id]);
                let mut made = vec![id];
                if let Some(l2) = inter_layer {
                    let id2 = l2.id;
                    c.im.doc.layers.push(l2);
                    opacity_track(c, id2, &vis, &alpha);
                    made.push(id2);
                }
                smart_vis(c, l, &made);
                let par = c.root.mul(&chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x))));
                record_motion(c, l, par, &made);
                // أقنعة موهو داخل المجموعة: 0 مقنّعة، 1 بدون، 2/4/6 تضيف للقناع وتنرسم، 5/7 قناع مخفي
                if c.mask_on {
                    let mode = c.mask_mode.or_else(|| l.get("masking").and_then(|m| m.as_i64())).unwrap_or(0);
                    c.masking(mode, &[id]);
                }
            }
            "BoneLayer" | "GroupLayer" | "SwitchLayer" => {
                // طبقة العظام: تحويلها (مع آبائها) يصير جذر لكل شي تحتها
                let saved_root = c.root;
                let saved_b = (c.bbase, c.bcount);
                // الحركات الذكية تأثر على الي جوّا طبقة عظامها بس (شخصية بسبع زوايا كل وحدة إلها عظامها بنفس الأسماء)
                let saved_smart = c.smart.len();
                // طبقة التبديل بموهو هي هم طبقة عظام: إذا إلها هيكل خاص (قدم، فم) نقاط خياراتها تأشر على عظامه هو
                let rigged = ty == "BoneLayer" || (ty == "SwitchLayer" && l.pointer("/skeleton/bones").and_then(|b| b.as_array()).map_or(false, |b| !b.is_empty()));
                if rigged {
                    let up = chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x)));
                    c.root = c.root.mul(&up).mul(&Aff::of_layer(l));
                    let b0 = c.bones.len();
                    skeleton(c, l, lbone);
                    // صاحب العظام: أعلى طبقة عظام بالمسار (الشخصية)، لأدراج العظام
                    let owner = match &group { Some(g) if !g.is_empty() => g.split('/').next().unwrap_or(g).to_string(), _ => name.clone() };
                    let ids: Vec<Id> = c.bones[b0..].to_vec();
                    for b in c.im.doc.bones.iter_mut() { if ids.contains(&b.id) { b.owner = Some(owner.clone()); } }
                    // الطبقات جوّا هالهيكل تشير لعظامه هو بس (حتى لو قبله هيكل ثاني)
                    if c.bones.len() > b0 { c.bbase = b0; c.bcount = c.bones.len() - b0; }
                    c.in_bones += 1;
                }
                let Some(kids) = l.get("layers").and_then(|k| k.as_array()) else { c.root = saved_root; c.smart.truncate(saved_smart); (c.bbase, c.bcount) = saved_b; if rigged { c.in_bones -= 1; } continue };
                let first = c.im.doc.layers.len();
                if ty == "SwitchLayer" {
                    c.switches += 1;
                    let sel = switch_sel(l, c);
                    let kn: Vec<String> = kids.iter().map(|k| k.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string()).collect();
                    let sch: Vec<&Value> = if rigged { vec![] } else { chain.iter().copied().chain(std::iter::once(l)).collect() };
                    let mut options = vec![];
                    let saved_mode = c.mask_mode;
                    if c.mask_on { c.mask_mode = Some(saved_mode.or_else(|| l.get("masking").and_then(|m| m.as_i64())).unwrap_or(0)); }
                    for (ki, kid) in kids.iter().enumerate() {
                        let before = c.im.doc.layers.len();
                        layers(c, std::slice::from_ref(kid), Some(path.clone()), lbone, styles, Some(vis.clone()), &sch);
                        options.push(SwitchOption { name: kn[ki].clone(), layers: c.im.doc.layers[before..].iter().map(|x| x.id).collect() });
                    }
                    c.mask_mode = saved_mode;
                    // بدون اختيار مطابق: موهو يعرض الطبقة الفوگانية
                    let top = kn.len().saturating_sub(1) as u32;
                    let idx = |n: &str| kn.iter().position(|x| x == n).map_or(top, |i| i as u32);
                    let mut keys: Vec<[u32; 2]> = vec![];
                    for (r, n) in sel.iter().enumerate() {
                        let o = idx(n);
                        if keys.last().map_or(true, |k| k[1] != o) { keys.push([r as u32, o]); }
                    }
                    let sid = c.im.doc.alloc();
                    let default = keys.first().map_or(top, |k| k[1]);
                    // العظام الذكية الي تختار خيار
                    if let Some(sk) = l.get("switch_keys") {
                        for (an, si) in c.smart.clone() {
                            let Some(p) = action(sk, &an) else { continue };
                            for smp in c.im.doc.smart_bones[si].samples.iter_mut() {
                                let v = sample_str(p, smp.t as f64);
                                if kn.contains(&v) { smp.switch.push((sid, idx(&v))); }
                            }
                        }
                    }
                    if options.iter().any(|o| !o.layers.is_empty()) {
                        c.im.doc.switches.push(SwitchSet { id: sid, name: name.clone(), options, keys, default });
                    }
                } else {
                    let gm = l.get("group_mask").and_then(|m| m.as_i64()).unwrap_or(0);
                    let own_mode = c.mask_mode.or_else(|| l.get("masking").and_then(|m| m.as_i64())).unwrap_or(0);
                    let saved = (c.mask_on, c.mask.clone(), c.mask_sub.clone(), c.mask_mode);
                    let b_group = c.im.doc.layers.len();
                    if gm != 0 { c.mask_on = true; c.mask.clear(); c.mask_sub.clear(); c.mask_mode = None; }
                    else if c.mask_on { c.mask_mode = Some(own_mode); }
                    let gch: Vec<&Value> = if rigged { vec![] } else { chain.iter().copied().chain(std::iter::once(l)).collect() };
                    let mut ranges: Vec<(String, usize, usize)> = vec![];
                    for kid in kids {
                        let b0 = c.im.doc.layers.len();
                        layers(c, std::slice::from_ref(kid), Some(path.clone()), lbone, styles, Some(vis.clone()), &gch);
                        ranges.push((kid.get("uuid").and_then(|u| u.as_str()).unwrap_or("").to_string(), b0, c.im.doc.layers.len()));
                    }
                    smart_order(c, l, &ranges);
                    if gm != 0 {
                        (c.mask_on, c.mask, c.mask_sub, c.mask_mode) = saved;
                        // مجموعة إلها قناعها الداخلي تتصرف ويا قناع أبوها كأنها طبقة وحدة: تنقص بيه (العين جوّا الراس)،
                        // لو تنضاف إله، لو تنطرح منه
                        if c.mask_on {
                            let made: Vec<Id> = c.im.doc.layers[b_group..].iter().map(|x| x.id).collect();
                            c.masking(own_mode, &made);
                        }
                    } else { c.mask_mode = saved.3; }
                }
                let ids: Vec<Id> = c.im.doc.layers[first..].iter().map(|x| x.id).collect();
                smart_vis(c, l, &ids);
                group_backs(c, l, &ids);
                let par = saved_root.mul(&chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x))));
                record_motion(c, l, par, &ids);
                c.root = saved_root;
                c.smart.truncate(saved_smart);
                (c.bbase, c.bcount) = saved_b;
                if rigged { c.in_bones -= 1; }
            }
            // رقعة موهو: دائرة على المفصل تنرسم بيها تعبئة الطبقة الهدف بدون خطوطها، حتى خط القطع بين
            // العضد والساعد (أو الفخذ والساق) ما يبين. الدائرة تتحرك ويا عظمتها، والتعبئة تتشوه ويا طبقتها.
            "PatchLayer" => {
                let Some(target) = l.get("target_layer_uuid").and_then(|u| u.as_str()).filter(|u| !u.is_empty()) else { continue };
                let up = c.root.mul(&chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x))));
                let m = up.mul(&Aff::of_layer(l));
                let ring: Vec<(f32, f32)> = (0..48).map(|i| {
                    let a = i as f64 / 48.0 * std::f64::consts::TAU;
                    let (x, y) = m.apply(PATCH_R * a.cos(), PATCH_R * a.sin());
                    c.px(x, y)
                }).collect();
                let mid = c.im.doc.alloc();
                let sid = c.im.doc.alloc();
                let mut circle = stroke(sid, &ring, 0xFF000000, 0.0, Some(0xFF000000), true, 1.0);
                circle.skin = skin_bez(lbone, lbone, 0.0, [0.0; 4]).map(|w| vec![w; ring.len()]);
                let mut mask = Layer::new_draw(mid, &format!("{name} (قناع)"));
                mask.group = group.clone();
                mask.visible = false;
                mask.cells[0].strokes = vec![circle];
                let id = c.im.doc.alloc();
                let mut patch = Layer::new_draw(id, &name);
                patch.group = group.clone();
                patch.clip = Some(mid);
                c.im.doc.layers.push(mask);
                c.im.doc.layers.push(patch);
                if c.mask_on && c.mask_mode.or_else(|| l.get("masking").and_then(|m| m.as_i64())).unwrap_or(0) == 0 { c.clip_to_masks(&[mid]); }
                let alpha = layer_alpha(l, chain, c);
                opacity_track(c, id, &vis, &alpha);
                smart_vis(c, l, &[id]);
                record_motion(c, l, up, &[mid]);
                c.patches.push((id, target.to_string()));
            }
            "ImageLayer" => {
                let path = l.pointer("/image_fileref/path").and_then(|p| p.as_str()).map(String::from)
                    .or_else(|| l.get("image_path").and_then(|p| p.as_str()).map(String::from)).unwrap_or_default();
                let Some(img) = find_file(c.files, &path).and_then(|b| super::raster::decode_any(b).ok()) else { c.media.2.push(path); continue };
                // العرض بوحدات موهو؛ الملفات القديمة ما تكتبه والصورة بيها على ارتفاع المشهد
                let wu = l.get("width").map(|v| f0(Some(v), 2.0)).filter(|w| *w > 0.0).unwrap_or(2.0 * img.w as f64 / img.h.max(1) as f64);
                let u = wu / img.w.max(1) as f64;
                let m = chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x))).mul(&Aff::of_layer(l));
                let at = |x: f64, y: f64| { let q = m.apply(x, y); c.px(q.0, q.1) };
                let (o, ex, ey) = (at(0.0, 0.0), at(u, 0.0), at(0.0, -u));
                let mut g = crate::geom::Affine { a: ex.0 - o.0, b: ex.1 - o.1, c: ey.0 - o.0, d: ey.1 - o.1, tx: o.0, ty: o.1 };
                // مربوطة بعظمة (الطبقة أو مجموعتها): إحداثياتها تصير بالنسبة للعظمة وتتحرك وياها
                let bone = lbone.and_then(|b| c.im.doc.bone_index(b).map(|i| (b, i)));
                if let Some(inv) = bone.and_then(|(_, i)| crate::rig::world(&c.im.doc, &crate::rig::rest_locals(&c.im.doc))[i].invert()) { g = inv.mul(&g); }
                let a = c.im.add_png(&name, img.w, img.h, crate::raster::encode_png(&img));
                let lid = super::raster::image_layer(c.im, &name, a, vec![[0.0, 0.0, img.w as f32, img.h as f32]], g.tx, g.ty, 1.0);
                let alpha = layer_alpha(l, chain, c);
                if let Some(x) = c.im.doc.layers.iter_mut().find(|x| x.id == lid) {
                    x.group = group.clone();
                    x.bone = bone.map(|b| b.0);
                    x.opacity = alpha.first().copied().unwrap_or(1.0);
                    if let Some(p) = x.image.as_mut() { p.rot = g.b.atan2(g.a); p.sx = g.a.hypot(g.b); p.sy = g.c.hypot(g.d) * g.det().signum(); }
                }
                opacity_track(c, lid, &vis, &alpha);
                smart_vis(c, l, &[lid]);
                let par = c.root.mul(&chain.iter().fold(Aff::ID, |m, x| m.mul(&Aff::of_layer(x))));
                record_motion(c, l, par, &[lid]);
                if c.mask_on {
                    let mode = c.mask_mode.or_else(|| l.get("masking").and_then(|m| m.as_i64())).unwrap_or(0);
                    c.masking(mode, &[lid]);
                }
                c.media.0 += 1;
            }
            "AudioLayer" => {
                let exts = [".wav", ".mp3", ".m4a", ".ogg", ".aac", ".aif", ".aiff", ".flac"];
                let path = file_ref(l, &exts).unwrap_or_default();
                let start = f0(l.get("timing_offset"), 0.0) as f32 * -1.0;
                let Some(bytes) = find_file(c.files, &path) else {
                    let base = path.rsplit(['/', '\\']).next().unwrap_or(&path).to_string();
                    c.im.doc.missing_audio.push(MissingAudio { name: if base.is_empty() { name.clone() } else { base }, start: start.max(0.0) });
                    c.media.2.push(if path.is_empty() { name.clone() } else { path });
                    continue
                };
                let ext = path.rsplit('.').next().unwrap_or("wav").to_lowercase();
                let mime = match ext.as_str() { "mp3" => "audio/mpeg", "m4a" | "aac" => "audio/mp4", "ogg" => "audio/ogg", "flac" => "audio/flac", "aif" | "aiff" => "audio/aiff", _ => "audio/wav" };
                let aid = c.im.doc.alloc();
                c.im.doc.assets.push(AssetRef { id: aid, name: name.clone(), mime: mime.into(), width: 0, height: 0 });
                c.im.assets.insert(aid, bytes.clone());
                let cid = c.im.doc.alloc();
                c.im.doc.audio.push(AudioClip { id: cid, asset: aid, name: name.clone(), start: start.max(0.0), volume: 1.0, trim: 0.0, muted: false, ..Default::default() });
                c.media.1 += 1;
            }
            _ => {}
        }
    }
}

pub fn is_moho_json(v: &Value) -> bool {
    v.get("mime_type").and_then(|m| m.as_str()).map(|m| m.contains("moho")).unwrap_or(false)
        || (v.get("project_data").is_some() && v.get("layers").is_some())
}

fn has_text(v: &Value) -> bool {
    v.get("layers").and_then(|l| l.as_array()).map_or(false, |ls| ls.iter().any(|l| l.get("type").and_then(|t| t.as_str()) == Some("TextLayer") || has_text(l)))
}

fn text_to_mesh(v: &mut Value) {
    let Some(ls) = v.get_mut("layers").and_then(|l| l.as_array_mut()) else { return };
    for l in ls {
        if l.get("type").and_then(|t| t.as_str()) == Some("TextLayer") {
            if let Some(mesh) = l.get_mut("mesh_layer").and_then(|m| m.get_mut("mesh")).map(|m| m.take()) {
                l["mesh"] = mesh;
                l["type"] = "MeshLayer".into();
            }
        }
        text_to_mesh(l);
    }
}

pub fn import(title: &str, v: &Value) -> Result<Imported, String> { import_with(title, v, &HashMap::new()) }

/// مثل import بس ويا ملفات الحزمة (صور وأصوات المشروع).
pub fn import_with(title: &str, v: &Value, files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    // طبقة النص بموهو بيها حروفها كأشكال جاهزة: تصير طبقة رسم بمكانها، بنفس شكل الخط الأصلي
    let expanded = has_text(v).then(|| { let mut d = v.clone(); text_to_mesh(&mut d); d });
    let v = expanded.as_ref().unwrap_or(v);
    let pd = v.get("project_data").ok_or("مشروع موهو بدون project_data")?;
    let w = pd.get("width").and_then(|x| x.as_u64()).unwrap_or(1280).clamp(1, 16384) as u32;
    let h = pd.get("height").and_then(|x| x.as_u64()).unwrap_or(720).clamp(1, 16384) as u32;
    let fps = pd.get("fps").and_then(|x| x.as_f64()).unwrap_or(24.0).round().clamp(1.0, 240.0) as u32;
    FPS.with(|x| x.set(fps as f64));
    let start = pd.get("start_frame").and_then(|x| x.as_i64()).unwrap_or(1);
    let end = pd.get("end_frame").and_then(|x| x.as_i64()).unwrap_or(start + 47);
    let frames = end.saturating_sub(start).saturating_add(1).clamp(1, 10_000) as u32;
    let mut im = Imported::new("Moho", title, w, h, fps, frames);
    if let Some(k) = pd.get("back_color") {
        // قناة اللون: 0..255 بالمشروع، وبعض النسخ تكتبها كسور 0..1
        let raw: Vec<f64> = ["r", "g", "b"].iter().map(|n| k.get(*n).and_then(|x| x.as_f64()).unwrap_or(255.0)).collect();
        let frac = ["r", "g", "b"].iter().all(|n| k.get(*n).map_or(true, |x| x.is_f64())) && raw.iter().all(|x| *x <= 1.0);
        let ch = |i: usize| (raw[i] * if frac { 255.0 } else { 1.0 }).round().clamp(0.0, 255.0) as u32;
        im.doc.background = 0xFF00_0000 | ch(0) << 16 | ch(1) << 8 | ch(2);
    }
    let styles: HashMap<String, Value> = v.get("styles").and_then(|s| s.as_array()).map(|a| a.iter()
        .flat_map(|s| {
            let mut v = Vec::new();
            if let Some(n) = s.get("name").and_then(|n| n.as_str()) { v.push((n.to_string(), s.clone())); }
            if let Some(u) = s.get("uuid").and_then(|n| n.as_str()) { v.push((u.to_string(), s.clone())); }
            v
        }).collect()).unwrap_or_default();
    // كاميرا موهو.
    // مكانها بأول إطار ينطبق على الرسم كله (حتى يطلع بنفس مكانه بالورقة)، وحركتها بعدين تصير مسارات كاميرا ريشة.
    let av = v.get("animated_values");
    let cam_at = |f: f64| -> (f64, f64, f64, f64) {
        let tr = av.and_then(|a| a.get("camera_track")).map(|ch| sample(ch, f)).unwrap_or_default();
        let (cx, cy, cz) = (tr.first().copied().unwrap_or(0.0), tr.get(1).copied().unwrap_or(0.0), tr.get(2).copied().unwrap_or(3.732051));
        let zoom = av.and_then(|a| a.get("camera_zoom")).map(|ch| sample(ch, f)).and_then(|z| z.first().copied()).unwrap_or(2.0);
        let roll = av.and_then(|a| a.get("camera_roll")).map(|ch| sample(ch, f)).and_then(|z| z.first().copied()).unwrap_or(0.0);
        // زاوية العدسة = 60° ÷ التقريب: الافتراضي الجديد (z=3.732، تقريب 2) والقديم (z=1.732، تقريب 1) الاثنين = الورقة كلها
        let sc = if cz > 1e-6 && zoom > 0.35 { 1.0 / (cz * (std::f64::consts::FRAC_PI_6 / zoom).tan()) } else { 1.0 };
        let sc = if sc.is_finite() && sc > 1e-3 && sc < 1e3 { sc } else { 1.0 };
        (cx, cy, sc, roll)
    };
    let (c0x, c0y, s0, r0) = cam_at(start as f64);
    let cam = {
        let (sn, cs) = (-r0).sin_cos();
        Aff([cs * s0, sn * s0, -sn * s0, cs * s0, 0.0, 0.0]).mul(&Aff([1.0, 0.0, 0.0, 1.0, -c0x, -c0y]))
    };
    let (bones, curves, shapes, switches, last, smart, cells, masks, dynamics, controls, targets, media) = {
        let mut flexi = HashMap::new();
        fn walk_flexi(ls: &[Value], out: &mut HashMap<String, Vec<usize>>) {
            for l in ls {
                if let (Some(u), Some(s)) = (l.get("uuid").and_then(|u| u.as_str()), l.get("flexi_bone_subset").and_then(|s| s.as_str())) {
                    let v: Vec<usize> = s.split('|').filter_map(|x| x.trim().parse().ok()).collect();
                    if !v.is_empty() { out.insert(u.to_string(), v); }
                }
                if let Some(k) = l.get("layers").and_then(|k| k.as_array()) { walk_flexi(k, out); }
            }
        }
        if let Some(ls) = v.get("layers").and_then(|l| l.as_array()) { walk_flexi(ls, &mut flexi); }
        let mut c = Ctx { root: cam, in_bones: 0, bbase: 0, bcount: 0, flexi, inter: Default::default(), k: h as f32 / 2.0, cx: w as f32 / 2.0, cy: h as f32 / 2.0, im: &mut im, bones: vec![], bone_seg: vec![], bone_str: vec![], rigs: vec![], frame_of: start.max(1), frames, smart: vec![], cells: 0, mask_on: false, mask: vec![], mask_sub: vec![], mask_mode: None, masks: 0, holes: HashMap::new(), curves: 0, shapes: 0, switches: 0, lmove: HashMap::new(),
            dynamics: 0, controls: 0, targets: vec![], by_uuid: HashMap::new(), patches: vec![], files, media: (0, 0, vec![]) };
        let ls = v.get("layers").and_then(|l| l.as_array()).ok_or("مشروع موهو بدون طبقات")?;
        layers(&mut c, ls, None, None, &styles, None, &[]);
        fill_patches(&mut c);
        motion_tracks(&mut c);
        let map = serde_json::json!({"start": c.frame_of, "k": c.k, "cx": c.cx, "cy": c.cy, "rigs": std::mem::take(&mut c.rigs)}).to_string();
        c.im.doc.meta.insert(super::moho_back::META.into(), map);
        (c.bones.len(), c.curves, c.shapes, c.switches, c.frames, c.im.doc.smart_bones.len(), c.cells, c.masks, c.dynamics, c.controls, c.targets.clone(), c.media.clone())
    };
    // حركة الكاميرا بعد أول إطار (نسبةً لمكانها بأول إطار المطبّق على الرسم):
    // ريشة: الشاشة = المركز + تدوير(-rot) × تقريب × (النقطة - المركز - (x,y))
    {
        let k = h as f64 / 2.0;
        let (sn0, cs0) = (-r0).sin_cos();
        let mut ch: [Vec<f32>; 4] = [vec![], vec![], vec![], vec![]];
        for r in 0..frames as usize {
            let (cx, cy, sc, roll) = cam_at((start + r as i64) as f64);
            let (dx, dy) = (cx - c0x, cy - c0y);
            let (rx, ry) = (dx * cs0 - dy * sn0, dx * sn0 + dy * cs0);
            ch[0].push((k * s0 * rx) as f32);
            ch[1].push((-k * s0 * ry) as f32);
            ch[2].push((sc / s0) as f32);
            ch[3].push((r0 - roll) as f32);
        }
        let rest = [0.0f32, 0.0, 1.0, 0.0];
        let chans = [Channel::X, Channel::Y, Channel::Sx, Channel::Rot];
        let mut moved = false;
        for (ci, vals) in ch.iter().enumerate() {
            let tol = if ci < 2 { 0.05 } else { 0.0005 };
            if vals.iter().all(|v| (v - rest[ci]).abs() < tol) { continue; }
            moved = true;
            let keys = super::sparse_keys(&vals, tol * 0.5);
            im.doc.tracks.retain(|t| !(t.target == Target::Camera && t.channel == chans[ci]));
            im.doc.tracks.push(Track { target: Target::Camera, channel: chans[ci], keys });
        }
        if moved { im.notes.push("حركة كاميرا موهو انستوردت (تحريك وتقريب ودوران)".into()); }
    }
    // اتجاه ثني كل ركبة: نختار الاتجاه الي يخلي الركبة بمكانها بوضع الراحة
    im.doc.frames = frames.max(last);
    if masks > 0 { im.notes.push(format!("{masks} طبقة مقنّعة بقناع مجموعتها (مثل موهو)")); }
    if smart > 0 { im.notes.push(format!("{smart} عظمة ذكية حية: دوّر العظمة وتتحرك الشخصية مثل موهو ({cells} شكل يتغير بالنقاط)")); }
    if im.doc.layers.is_empty() {
        if im.doc.bones.is_empty() { return Err("مشروع موهو ما بيه رسم ولا عظام نكدر نستوردها".into()); }
        // هيكل عظمي بس (بدون رسم): نخلي طبقة رسم فاضية حتى ترسم عليه وتربط
        let id = im.doc.alloc();
        im.doc.layers.push(Layer::new_draw(id, "رسم"));
        im.notes.push("المشروع هيكل عظمي بس بدون رسم؛ ارسم على الطبقة وتنربط بالعظام".into());
    }
    im.notes.insert(0, format!("{} طبقة رسم، {curves} منحنى، {shapes} شكل، {bones} عظمة{}", im.doc.layers.len(),
        if switches > 0 { format!("، {switches} طبقة تبديل (كل خيار طبقة)") } else { String::new() }));
    if im.doc.tracks.iter().any(|t| matches!(t.target, Target::Bone(_))) { im.notes.push("حركة العظام على الخط الزمني انستوردت بمفاتيحها".into()); }
    if !targets.is_empty() { im.notes.push(format!("{} هدف عظام (مثل تثبيت الرجل): حرّك عظمة الهدف وتنثني الرجل لها", targets.len())); }
    if dynamics > 0 { im.notes.push(format!("{dynamics} عظمة بيها فيزياء (تتأرجح وترجع، مثل الشعر)")); }
    if controls > 0 { im.notes.push(format!("{controls} عظمة تتبع زاوية عظمة ثانية")); }
    if media.0 > 0 { im.notes.push(format!("{} صورة انستوردت من الحزمة", media.0)); }
    if media.1 > 0 { im.notes.push(format!("{} صوت انستورد من الحزمة", media.1)); }
    if !media.2.is_empty() {
        im.notes.push(format!("ملفات يشير إلها المشروع وما كانت ويا الملف: {} — حطها ويا ملف موهو بنفس ملف zip وتنستورد", media.2.iter().map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()).collect::<Vec<_>>().join("، ")));
    }
    if v.to_string().contains("\"physics\":{\"enabled\":true") { super::note(&mut im.notes, "فيزياء الأجسام الصلبة بموهو (طبقات تطيح وتتصادم) ما انستوردت"); }
    order_controls(&mut im.doc);
    crate::smart::compact(&mut im.doc);
    Ok(im)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn val<T: serde::Serialize>(v: T) -> Value { serde_json::json!({"type":"Val","when":[0],"val":[v]}) }
    fn pt(x: f64, y: f64, bone: i64) -> Value {
        serde_json::json!({"position":{"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]},"width":val(1.0),"parent":bone})
    }
    fn mesh(name: &str, cx: f64, bone: i64, fill: [f64; 3]) -> Value {
        let ps: Vec<Value> = [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)].iter().map(|(x, y)| pt(cx + x, *y, bone)).collect();
        let cps: Vec<Value> = (0..4).map(|i| serde_json::json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
        serde_json::json!({"type":"MeshLayer","name":name,"visible":true,"parent_bone":-1,"mesh":{
            "points":ps,"curves":[{"num_points":4,"closed":true,"points":cps}],
            "shapes":[{"id":0,"has_fill":true,"has_outline":true,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},
              "style":{"fill_color":{"r":fill[0],"g":fill[1],"b":fill[2],"a":1.0},"line_color":{"r":0,"g":0,"b":0,"a":1},"line_width":0.01}}]}})
    }
    #[test]
    fn static_shape_order_is_ignored_and_patch_hides_joint_line() {
        let render = |v: &Value| {
            let im = import("t", v).unwrap();
            let assets = crate::raster::decode_assets(&HashMap::new());
            let img = crate::raster::rasterize(&im.doc, &crate::render::draw_list(&im.doc, 0.0, None), &assets, 1.0, true);
            (im, img)
        };
        // شكلين فوگ بعض: ترتيب الملف (0 ثم 1) هو الصح، وshape_order القديمة معكوسة
        let mut a = mesh("a", 0.0, -1, [1.0, 0.0, 0.0]);
        let mut top = a["mesh"]["shapes"][0].clone();
        top["id"] = 1.into();
        top["style"]["fill_color"] = serde_json::json!({"r":0,"g":0,"b":1,"a":1});
        a["mesh"]["shapes"].as_array_mut().unwrap().push(top);
        a["mesh"]["shape_order"] = serde_json::json!({"type":"String","when":[0],"val":["1|0"]});
        let doc = |ls: Vec<Value>| serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":2},"layers":ls});
        let px = |img: &crate::raster::Rgba, x: u32, y: u32| { let i = ((y * img.w + x) * 4) as usize; [img.px[i], img.px[i + 1], img.px[i + 2]] };
        a["mesh"]["anim_shape_order"] = false.into();
        let (_, img) = render(&doc(vec![a.clone()]));
        assert!(px(&img, 200, 100)[2] > 200, "{:?}", px(&img, 200, 100));
        a["mesh"]["anim_shape_order"] = true.into();
        let (_, img) = render(&doc(vec![a]));
        assert!(px(&img, 200, 100)[0] > 200, "{:?}", px(&img, 200, 100));
        // عضد وساعد متداخلين: خط الساعد يقطع العضد، والرقعة تخفيه
        let mut up = mesh("up", 0.0, -1, [1.0, 1.0, 0.0]);
        up["uuid"] = "U".into();
        let low = mesh("low", 0.12, -1, [1.0, 1.0, 0.0]);
        let patch = serde_json::json!({"type":"PatchLayer","name":"p","visible":true,"parent_bone":-1,"target_layer_uuid":"U",
            "transforms":{"translation":{"x":0.02,"y":0.0,"z":0.0},"scale":{"x":0.1,"y":0.1,"z":0.1}}});
        let (_, img) = render(&doc(vec![up.clone(), low.clone()]));
        assert!(px(&img, 202, 100)[0] < 128, "بدون رقعة لازم يبين الخط {:?}", px(&img, 202, 100));
        let (im, img) = render(&doc(vec![up, low.clone(), patch.clone()]));
        assert!(px(&img, 202, 100)[0] > 200, "الرقعة ما أخفت الخط {:?}", px(&img, 202, 100));
        assert_eq!(im.doc.layers.len(), 4);
        // رقعة هدفها مفقود: ما تبقى طبقات فارغة
        assert_eq!(import("t", &doc(vec![low, patch])).unwrap().doc.layers.len(), 1);
    }
    #[test]
    fn position_control_follows_source_through_a_chain() {
        let bone = |name: &str, y: f64, posc: i64, k: f64, anim: Value| serde_json::json!({"name":name,"parent":-1,"length":0.1,"strength":0.0,
            "anim_pos":anim,"anim_angle":val(0.0),"anim_scale":val(1.0),"pos_control_parent":posc,"pos_control_scale":{"x":k,"y":k},
            "_y":y});
        let still = |y: f64| serde_json::json!({"type":"Vec2","when":[0],"val":[{"x":0.0,"y":y}]});
        // أ يتبع ب بنص المسافة، وب يتبع ج بالعكس (مكتوبين بالترتيب الصعب)
        let mv = serde_json::json!({"type":"Vec2","when":[0,1,11],"val":[{"x":0.0,"y":0.5},{"x":0.0,"y":0.5},{"x":0.4,"y":0.5}],"interp":[{"im":0},{"im":0},{"im":0}]});
        let v = serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":11},"layers":[{"type":"BoneLayer","name":"r","visible":true,"parent_bone":-1,
            "skeleton":{"bones":[bone("a",-0.5,1,0.5,still(-0.5)), bone("b",0.0,2,-1.0,still(0.0)), bone("c",0.5,-1,1.0,mv)]},"layers":[mesh("m",0.0,0,[1.0,0.0,0.0])]}]});
        let im = import("t", &v).unwrap();
        let p = crate::anim::evaluate(&im.doc, 10.0);
        let dx = |i: usize| p.locals[i].x - im.doc.bones[i].x;
        assert!((dx(2) - 40.0).abs() < 0.5 && (dx(1) + 40.0).abs() < 0.5 && (dx(0) + 20.0).abs() < 0.5, "{} {} {}", dx(2), dx(1), dx(0));
    }
    #[test]
    fn camera_motion_matches_static_camera_each_frame() {
        // كاميرا تتحرك (تحريك + تقريب + دوران) لازم ترسم كل إطار مثل ملف كاميرته ثابتة بنفس المكان
        let doc_with = |cam: Value| serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":11},
            "animated_values": cam,
            "layers":[mesh("a",-0.4,-1,[1.0,0.0,0.0]), mesh("b",0.5,-1,[0.0,0.0,1.0])]});
        let cam_anim = serde_json::json!({
            "camera_track":{"type":"Vec3","when":[1,11],"val":[{"x":0.1,"y":0.0,"z":3.732051},{"x":0.4,"y":0.3,"z":3.732051}]},
            "camera_zoom":{"type":"Val","when":[1,11],"val":[2.0,3.0]},
            "camera_roll":{"type":"Val","when":[1,11],"val":[0.0,0.4]}});
        let moving = import("t", &doc_with(cam_anim)).unwrap();
        assert!(moving.doc.tracks.iter().any(|t| t.target == Target::Camera), "ما انستوردت حركة الكاميرا");
        let centroid = |im: &Imported, f: f32| -> [(f32, f32); 2] {
            let assets = crate::raster::decode_assets(&HashMap::new());
            let img = crate::raster::rasterize(&im.doc, &crate::render::draw_list(&im.doc, f, None), &assets, 1.0, true);
            let mut acc = [(0.0f32, 0.0f32, 0.0f32); 2];
            for y in 0..img.h { for x in 0..img.w {
                let i = ((y * img.w + x) * 4) as usize;
                let (r, g, b) = (img.px[i], img.px[i + 1], img.px[i + 2]);
                let k = if r > 200 && g < 60 && b < 60 { 0 } else if b > 200 && r < 60 && g < 60 { 1 } else { continue };
                acc[k].0 += x as f32; acc[k].1 += y as f32; acc[k].2 += 1.0;
            }}
            [(acc[0].0 / acc[0].2, acc[0].1 / acc[0].2), (acc[1].0 / acc[1].2, acc[1].1 / acc[1].2)]
        };
        for r in [0u32, 4, 10] {
            let u = r as f64 / 10.0;
            let st = serde_json::json!({
                "camera_track":{"type":"Vec3","when":[0],"val":[{"x":0.1 + 0.3 * u,"y":0.3 * u,"z":3.732051}]},
                "camera_zoom":{"type":"Val","when":[0],"val":[2.0 + u]},
                "camera_roll":{"type":"Val","when":[0],"val":[0.4 * u]}});
            let fixed = import("t", &doc_with(st)).unwrap();
            let (a, b) = (centroid(&moving, r as f32), centroid(&fixed, 0.0));
            for k in 0..2 {
                let d = (a[k].0 - b[k].0).hypot(a[k].1 - b[k].1);
                assert!(d < 2.0, "إطار {r} شكل {k}: الكاميرا المتحركة {:?} والثابتة {:?}", a[k], b[k]);
            }
        }
    }
    #[test]
    fn flipped_bone_layer_mirrors_bones() {
        // طبقة عظام مقلوبة أفقياً (مثل الحمار بملف 365): العظام لازم تنعكس، مو تنقلب 180° (الأرجل كانت تتشوه)
        let bones = serde_json::json!({"bones":[
            {"name":"root","parent":-1,"length":1.0,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":0.0,"y":0.0}]},"anim_angle":val(0.0),"anim_scale":val(1.0)},
            {"name":"leg","parent":0,"length":0.5,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":1.0,"y":0.0}]},"anim_angle":val(1.0),"anim_scale":val(1.0)}]});
        let doc = serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,
            "transforms":{"flip_h":{"type":"Bool","when":[0],"val":[true]}},"skeleton":bones,"layers":[]}]});
        let d = import("t", &doc).unwrap().doc;
        let w = crate::rig::world(&d, &crate::rig::rest_locals(&d));
        let tip = w[1].apply(d.bones[1].length, 0.0);
        // بموهو: رأس الرجل (1+0.5cos1, 0.5sin1)، بعد القلب x سالبة؛ بالبكسل 200+x*100 و 100-y*100
        let (ex, ey) = (200.0 - (1.0 + 0.5 * 1f32.cos()) * 100.0, 100.0 - 0.5 * 1f32.sin() * 100.0);
        assert!((tip.0 - ex).abs() < 1.0 && (tip.1 - ey).abs() < 1.0, "رأس العظمة {:?} والمتوقع ({ex},{ey})", tip);
    }
    #[test]
    fn bone_layer_scale_and_open_curve() {
        // طبقة عظام مصغّرة لربع حجمها ومزاحة (مثل ملف الورقة الساقطة): الرسم لازم يتصغّر وياها ويبقى بالورقة
        let tr = |sx: f64, tx: f64, ty: f64| serde_json::json!({"translation":{"type":"Vec3","when":[0],"val":[{"x":tx,"y":ty,"z":0}]},
            "scale":{"type":"Vec3","when":[0],"val":[{"x":sx,"y":sx,"z":sx}]}});
        let zig: Vec<Value> = [(-2.0, 0.6), (2.0, 0.4), (-2.0, 0.2), (2.0, 0.0)].iter().map(|(x, y)| pt(*x, *y, -1)).collect();
        let cps: Vec<Value> = (0..4).map(|i| serde_json::json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
        let guide = serde_json::json!({"type":"MeshLayer","name":"guide","visible":true,"parent_bone":-1,"mesh":{
            "points":zig,"curves":[{"num_points":4,"closed":false,"points":cps}],
            "shapes":[{"id":0,"has_fill":false,"has_outline":true,"edges":{"curve":[0,0,0],"segment":[0,1,2]},
              "style":{"line_color":{"r":0,"g":0,"b":0,"a":1},"line_width":0.01}}]}});
        let doc = serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"transforms":tr(0.25, 0.5, 0.25),"skeleton":{"bones":[
              {"name":"root","parent":-1,"length":0.5,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":4.0,"y":0}]},
               "anim_angle":val(0.0),"anim_scale":val(1.0)}]},
            "layers":[mesh("leaf",4.0,0,[0.0,1.0,0.0])]},
            {"type":"GroupLayer","name":"spacing","visible":true,"layers":[guide]}]});
        let d = import("t", &doc).unwrap().doc;
        let pts = |n: &str| -> Vec<(f32, f32)> { d.layers.iter().filter(|l| l.name == n).flat_map(|l| l.cells.iter().flat_map(|c| c.strokes.iter().flat_map(|s| s.points.iter().map(|p| (p.x, p.y))))).collect() };
        // الورقة: x=4 بموهو ← 4*0.25+0.5 = 1.5 ← 200 + 1.5*100 = 350 (داخل الورقة 400)
        let leaf = pts("leaf");
        assert!(!leaf.is_empty());
        for (x, y) in &leaf { assert!(*x > 340.0 && *x < 360.0 && *y > 0.0 && *y < 200.0, "الورقة بره مكانها: {x},{y}"); }
        let b = &d.bones[0];
        assert!((b.x - 350.0).abs() < 1.0 && (b.length - 12.5).abs() < 0.5, "العظمة ما تحجّمت ويا طبقتها: {} {}", b.x, b.length);
        // خط الإرشاد برا طبقة العظام: ما ينربط بالعظام، ومفتوح (بدون ضلع راجع من آخره لأوله)
        let g: Vec<&Stroke> = d.layers.iter().filter(|l| l.name == "guide").flat_map(|l| l.cells.iter().flat_map(|c| c.strokes.iter())).collect();
        assert!(!g.is_empty());
        assert!(g.iter().all(|s| s.skin.is_none()), "خط الإرشاد انربط بعظمة");
        assert!(g.iter().all(|s| !s.closed), "الخط المفتوح انرسم مسكّر");
    }
    #[test]
    fn moho_bones_shapes_switch() {
        let doc = serde_json::json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[
              {"name":"root","parent":-1,"length":0.5,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":0,"y":0}]},
               "anim_angle":{"type":"Val","when":[0,5],"val":[0.0,1.0]},"anim_scale":val(1.0)}]},
            "layers":[mesh("body",0.0,0,[1.0,0.0,0.0]),
              {"type":"SwitchLayer","name":"hands","visible":true,"switch_keys":{"type":"String","when":[0,3],"val":["a","b"]},
               "layers":[mesh("a",0.5,-2,[0.0,1.0,0.0]), mesh("b",0.5,-2,[0.0,0.0,1.0])]}]}]});
        assert!(is_moho_json(&doc));
        let im = import("t", &doc).unwrap();
        let d = &im.doc;
        assert_eq!(d.bones.len(), 1);
        assert_eq!(d.layers.len(), 3);
        let body = &d.layers[0].cells[0].strokes[0];
        assert_eq!(body.fill, Some(0xFFFF0000));
        assert!(body.skin.is_some(), "النقاط مربوطة بالعظمة");
        // مركز الشاشة = (0,0) بموهو، ووحدة = نص الارتفاع
        let xs: Vec<f32> = body.points.iter().map(|p| p.x).collect();
        assert!((xs.iter().cloned().fold(f32::MAX, f32::min) - 190.0).abs() < 1.5);
        // حركة العظمة انخبزت، وطبقتا التبديل تتبادلان الظهور
        assert!(d.tracks.iter().any(|t| matches!(t.target, Target::Bone(_)) && t.channel == Channel::Rot));
        // طبقة التبديل صارت حية: خياران، والمختار يتبدل بالإطار 2
        assert_eq!(d.switches.len(), 1);
        let sw = &d.switches[0];
        assert_eq!(sw.options.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(sw.keys, vec![[0, 0], [2, 1]]);
        let p0 = crate::anim::evaluate(d, 0.0);
        let p3 = crate::anim::evaluate(d, 3.0);
        assert!(p0.layer_opacity[1] > 0.5 && p0.layer_opacity[2] < 0.5);
        assert!(p3.layer_opacity[1] < 0.5 && p3.layer_opacity[2] > 0.5);
    }
}

#[cfg(test)]
mod leg_tests {
    use super::*;
    use serde_json::json;
    fn bone(name: &str, parent: i64, x: f64, y: f64, a: f64) -> Value {
        json!({"name":name,"parent":parent,"length":0.3,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]},
               "anim_angle":{"type":"Val","when":[0],"val":[a]},"anim_scale":{"type":"Val","when":[0],"val":[1.0]}})
    }
    #[test]
    fn targets_dynamics_image_and_sound() {
        // ورك ← ساق (هدفها «القدم») + عظمة شعر بفيزياء + صورة وصوت من داخل الحزمة
        let mut shin = bone("shin", 0, 0.3, 0.0, 0.3);
        shin["target_bone"] = json!({"type":"Int","when":[0],"val":[2]});
        let mut hair = bone("hair", -1, 0.0, 0.5, 1.5);
        hair["bone_dynamics"] = json!(true); hair["angle_dynamics"] = json!(true);
        hair["spring_force"] = json!({"type":"Val","when":[0],"val":[3.0]});
        let doc = json!({"project_data":{"width":400,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[
              bone("thigh", -1, 0.0, 0.0, -1.2), shin, bone("foot", -1, 0.4, -0.5, 0.0), hair]},
            "layers":[
              {"type":"ImageLayer","name":"bg","visible":true,"image_fileref":{"path":"C:/x/Images/sky.PNG"}},
              {"type":"ImageLayer","name":"ghost","visible":true,"image_path":"missing.jpg"},
              {"type":"AudioLayer","name":"voice","visible":true,"audio_path":"Sounds/hi.wav","timing_offset":{"type":"Val","when":[0],"val":[-12.0]}}]}]});
        let px = crate::raster::encode_png(&crate::raster::Rgba { w: 4, h: 2, px: vec![200; 32] });
        let files: HashMap<String, Vec<u8>> = [("proj/Images/sky.png".to_string(), px), ("proj/Sounds/hi.wav".to_string(), b"RIFF0000WAVE".to_vec())].into_iter().collect();
        let im = import_with("t", &doc, &files).unwrap();
        let d = &im.doc;
        assert_eq!(d.ik_chains.len(), 1, "سلسلة هدف للساق");
        assert_eq!(d.ik_chains[0].bones.len(), 2);
        assert!(d.fx.iter().any(|f| matches!(f, crate::fx::Fx::IkPin { .. })));
        assert!(d.fx.iter().any(|f| matches!(f, crate::fx::Fx::Spring { .. })), "فيزياء الشعر");
        assert_eq!(d.layers.iter().filter(|l| l.image.is_some()).count(), 1, "الصورة الموجودة بس");
        assert_eq!(d.audio.len(), 1);
        assert!((d.audio[0].start - 12.0).abs() < 1e-3);
        assert!(im.notes.iter().any(|n| n.contains("missing.jpg")), "ملاحظة بالملف الناقص: {:?}", im.notes);
    }
}

#[cfg(test)]
mod smart_tests {
    use super::*;
    use serde_json::json;
    /// قرص تحكم جنب الجسم، ونقاط حرة: كل طبقة تلحق جهتها بس (القرص ما ينمط ويا الجسم، والجسم ما ينسحب ويا القرص).
    #[test]
    fn dial_and_body_do_not_share_free_points() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let mesh = |name: &str, p: [(f64, f64); 4]| {
            let pts: Vec<Value> = p.iter().map(|p| json!({"position":v2(p.0, p.1),"parent":-2})).collect();
            let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
            json!({"type":"MeshLayer","name":name,"visible":true,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},"style":{"fill_color":{"r":1,"g":0,"b":0,"a":1}}}]}})
        };
        let ang = |a: Value| json!({"type":"Val","when":[0],"val":[0.0],"actions":a});
        let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[
              {"name":"body","parent":-1,"length":0.4,"anim_pos":v2(0.0, 0.0),"anim_angle":ang(json!([]))},
              {"name":"dial","parent":-1,"length":0.1,"anim_pos":v2(0.8, 0.0),"anim_angle":ang(json!([{"name":"dial","pose":{"type":"Val","when":[0,10],"val":[0.0,1.0]}}]))}]},
            "layers":[
              // نقطة من القرص أقرب للجسم، ونقطة من الجسم أقرب للقرص
              mesh("wheel", [(0.55, -0.1), (0.95, -0.1), (0.95, 0.1), (0.75, 0.1)]),
              mesh("torso", [(-0.1, -0.1), (0.65, -0.1), (0.4, 0.1), (-0.1, 0.1)])]}]});
        let d = import("t", &doc).unwrap().doc;
        for (n, b) in [("wheel", "dial"), ("torso", "body")] {
            let id = d.bones.iter().find(|x| x.name == b).unwrap().id;
            let l = d.layers.iter().find(|l| l.name == n).unwrap();
            assert!(l.cells[0].strokes.iter().flat_map(|s| s.skin.iter().flatten()).all(|w| w.b0 == id && w.w1 == 0.0), "{n}");
        }
    }
    /// هيكل متداخل (راس الحمار، رجل الدمية) مربوط بعظمة دايرة ومتحركة: وضع الراحة ما يتغير، ومن تتحرك العظمة يتحرك وياها قطعة وحدة.
    #[test]
    fn nested_skeleton_follows_its_parent_bone() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let val = |w: Value, v: Value| json!({"type":"Val","when":w,"val":v,"interp":[{"im":0,"v1":0,"v2":0},{"im":0,"v1":0,"v2":0}]});
        let make = |pb: i64| {
            let bones = json!([{"name":"body","parent":-1,"length":0.5,"anim_pos":v2(0.2, -0.3),"anim_angle":val(json!([0,1,9]), json!([1.2,1.2,2.0]))}]);
            let head = json!([{"name":"head","parent":-1,"length":0.3,"anim_pos":v2(0.3, 0.2),"anim_angle":val(json!([0,1,9]), json!([0.4,0.4,0.9]))},
                {"name":"ear","parent":0,"length":0.1,"anim_pos":v2(0.3, 0.0),"anim_angle":val(json!([0]), json!([0.5]))}]);
            let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
              "layers":[{"type":"BoneLayer","name":"rig","visible":true,"parent_bone":-1,"skeleton":{"bones":bones},
                "layers":[{"type":"BoneLayer","name":"h","visible":true,"parent_bone":pb,"skeleton":{"bones":head},"layers":[]}]}]});
            import("t", &doc).unwrap().doc
        };
        let (free, held) = (make(-1), make(0));
        let at = |d: &Document, f: f32| crate::rig::world(d, &crate::anim::evaluate(d, f).locals);
        let same = |a: &crate::geom::Affine, b: &crate::geom::Affine| (a.tx - b.tx).abs() < 0.2 && (a.ty - b.ty).abs() < 0.2 && crate::geom::wrap_angle(a.angle() - b.angle()).abs() < 0.01;
        let (f0, h0) = (at(&free, 0.0), at(&held, 0.0));
        for i in 0..3 { assert!(same(&f0[i], &h0[i]), "الراحة {i}: {:?} {:?}", f0[i], h0[i]); }
        // بعد الحركة: مكان الراس = حركة الجسم فوق حركته هو
        let (f1, h1) = (at(&free, 8.0), at(&held, 8.0));
        let body = f1[0].mul(&f0[0].invert().unwrap());
        for i in 1..3 { let w = body.mul(&f1[i]); assert!(same(&w, &h1[i]), "الحركة {i}: {w:?} {:?}", h1[i]); }
    }
    /// كف بهيكل أصابع خاص بيه، مربوط بعظمة الذراع: النقطة بلا ربط تتبع أقرب إصبع مو الذراع (وإلا الكف ينمط للكوع).
    #[test]
    fn hand_with_its_own_fingers_moves_as_one() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let val = |w: Value, v: Value| json!({"type":"Val","when":w,"val":v,"interp":[{"im":0,"v1":0,"v2":0},{"im":0,"v1":0,"v2":0}]});
        let pts: Vec<Value> = [(0.5, 0.0, -1), (0.6, 0.1, 0), (0.7, 0.0, -1), (0.6, -0.1, 0)].iter().map(|p| json!({"position":v2(p.0, p.1),"parent":p.2})).collect();
        let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
        let doc = json!({"project_data":{"width":400,"height":400,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"body","visible":true,"parent_bone":-1,"skeleton":{"bones":[{"name":"arm","parent":-1,"length":0.5,"anim_pos":v2(0.0, 0.0),"anim_angle":val(json!([0]), json!([0.0]))}]},
            "layers":[{"type":"BoneLayer","name":"hand","visible":true,"parent_bone":0,"skeleton":{"bones":[{"name":"palm","parent":-1,"length":0.2,"anim_pos":v2(0.5, 0.0),"anim_angle":val(json!([0,1,9]), json!([0.0,0.0,2.4]))}]},
              "layers":[{"type":"MeshLayer","name":"palm","visible":true,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                "shapes":[{"has_fill":true,"has_outline":false,"style":{"fill_color":{"val":[{"r":1.0,"g":0.0,"b":0.0,"a":1.0}]}},"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]}}]}}]}]}]});
        let d = import("t", &doc).unwrap().doc;
        let palm = d.bones.iter().find(|b| b.name == "palm").unwrap().id;
        let l = d.layers.iter().find(|l| l.name == "palm").unwrap();
        for w in l.cells[0].strokes[0].skin.as_ref().unwrap() { assert_eq!(w.b0, palm, "كل نقاط الكف على عظمة الكف"); }
        assert!(crate::check::distortion(&d, 1, (0, u32::MAX)).tears.is_empty());
        // نفس الكف وقطعة منه لازگة بالذراع: الفاحص يلگاها بمكانها وبإطارها
        let mut bad = d.clone();
        let arm = bad.bones.iter().find(|b| b.name == "arm").unwrap().id;
        let l = bad.layers.iter_mut().find(|l| l.name == "palm").unwrap();
        let sk = l.cells[0].strokes[0].skin.as_mut().unwrap();
        let n = sk.len(); for w in sk[..n / 4].iter_mut() { *w = SkinW::from_pairs(vec![(arm, 1.0)]); }
        let c = crate::check::distortion(&bad, 1, (0, u32::MAX));
        assert_eq!(c.tears.len(), 1, "{c:?}");
        assert!(c.tears[0].worst >= 6 && c.tears[0].from > 0, "{:?}", c.tears[0]);
        assert!(crate::check::distortion(&bad, 1, (0, 1)).tears.is_empty(), "البداية سليمة");
    }
    /// قوة العظمة صفر بموهو = ما تسحب النقاط الحرة (اليد الواگفة جنب الورك ما تاخذ الورك وياها)؛ وإذا كلهن صفر فالأقرب مثل قبل.
    #[test]
    fn zero_strength_bones_do_not_pull_free_points() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let make = |spine: f64| {
            let pts: Vec<Value> = [(0.2, 0.0), (0.2, 0.2), (0.1, 0.1)].iter().map(|p| json!({"position":v2(p.0, p.1),"parent":-2})).collect();
            let cps: Vec<Value> = (0..3).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
            let bone = |n: &str, x: f64, st: f64| json!({"name":n,"parent":-1,"length":0.4,"strength":st,"anim_pos":v2(x, -0.1),"anim_angle":{"type":"Val","when":[0],"val":[1.5708]}});
            let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
              "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[bone("spine", 0.0, spine), bone("hand", 0.21, 0.0)]},
                "layers":[{"type":"MeshLayer","name":"torso","visible":true,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                    "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0],"segment":[0,1,2]},"style":{"fill_color":{"r":1,"g":0,"b":0,"a":1}}}]}}]}]});
            let d = import("t", &doc).unwrap().doc;
            let hand = d.bones.iter().find(|b| b.name == "hand").unwrap().id;
            d.layers[0].cells[0].strokes.iter().flat_map(|s| s.skin.iter().flatten()).filter(|w| (w.b0 == hand && w.w1 < 1.0) || (w.b1 == hand && w.w1 > 0.0)).count()
        };
        assert_eq!(make(1.0), 0);
        assert!(make(0.0) > 0);
    }
    /// طبقة مربوطة بعظمة ونقاطها بيها رقم عظمة ثانية (باقي من النسخ): ربط الطبقة يغلب.
    #[test]
    fn layer_bone_beats_stale_point_bones() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let pts: Vec<Value> = [(0.4, 0.0), (0.6, 0.0), (0.5, 0.2)].iter().map(|p| json!({"position":v2(p.0, p.1),"parent":0})).collect();
        let cps: Vec<Value> = (0..3).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
        let bone = |n: &str, x: f64| json!({"name":n,"parent":-1,"length":0.2,"anim_pos":v2(x, 0.0),"anim_angle":{"type":"Val","when":[0],"val":[0.0]}});
        let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[bone("left", -0.5), bone("right", 0.5)]},
            "layers":[{"type":"MeshLayer","name":"knee","visible":true,"parent_bone":1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0],"segment":[0,1,2]},"style":{"fill_color":{"r":1,"g":0,"b":0,"a":1}}}]}}]}]});
        let d = import("t", &doc).unwrap().doc;
        let right = d.bones.iter().find(|b| b.name == "right").unwrap().id;
        assert!(d.layers[0].cells[0].strokes.iter().flat_map(|s| s.skin.iter().flatten()).all(|w| w.b0 == right && w.w1 == 0.0));
    }
    /// حذاء: مجموعته مربوطة بالقدم، والطبقة الي بداخلها عليها رقم الحنج (باقي من النسخ) => تمشي ويا القدم. وساعد بمجموعة الذراع يبقى على الساعد.
    #[test]
    fn a_group_on_a_bone_beats_an_unrelated_layer_bone() {
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]});
        let pts: Vec<Value> = [(0.4, 0.0), (0.6, 0.0), (0.5, 0.2)].iter().map(|p| json!({"position":v2(p.0, p.1),"parent":-2})).collect();
        let cps: Vec<Value> = (0..3).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
        let bone = |n: &str, p: i64| json!({"name":n,"parent":p,"length":0.2,"anim_pos":v2(0.1, 0.0),"anim_angle":{"type":"Val","when":[0],"val":[0.0]}});
        for (pb, want) in [(1, "foot"), (2, "toe"), (0, "foot")] {
            let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
              "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[bone("foot", -1), bone("jaw", -1), bone("toe", 0)]},
                "layers":[{"type":"GroupLayer","name":"shoe","visible":true,"parent_bone":0,"layers":[{"type":"MeshLayer","name":"sole","visible":true,"parent_bone":pb,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                    "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0],"segment":[0,1,2]},"style":{"fill_color":{"r":1,"g":0,"b":0,"a":1}}}]}}]}]}]});
            let d = import("t", &doc).unwrap().doc;
            let id = d.bones.iter().find(|b| b.name == want).unwrap().id;
            assert!(d.layers[0].cells[0].strokes.iter().flat_map(|s| s.skin.iter().flatten()).all(|w| w.b0 == id && w.w1 == 0.0), "{pb}");
        }
    }
    #[test]
    fn smart_bone_drives_points_and_switch_live() {
        // عظمة «فم» ذكية: دورانها من 0 إلى 1 راديان يفتح الفم (نقطة تنزل) ويختار خيار «مفتوح»
        let act = |pose: Value| json!([{"name":"فم","pose":pose}]);
        let pt = |x: f64, y: f64, dy: Option<f64>| {
            let mut p = json!({"position":{"type":"Vec2","when":[0],"val":[{"x":x,"y":y}]},"parent":0});
            if let Some(d) = dy { p["position"]["actions"] = act(json!({"type":"Vec2","when":[0,10],"val":[{"x":x,"y":y},{"x":x,"y":y-d}]})); }
            p
        };
        let cps: Vec<Value> = (0..3).map(|i| json!({"point":i,"segments_on":true,"smoothness":{"type":"Val","when":[0],"val":[0.0]}})).collect();
        let mesh = |name: &str, pts: Vec<Value>| json!({"type":"MeshLayer","name":name,"visible":true,"mesh":{"points":pts,
            "curves":[{"closed":true,"points":cps}],
            "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0],"segment":[0,1,2]},"style":{"fill_color":{"r":1,"g":0,"b":0,"a":1}}}]}});
        let doc = json!({"project_data":{"width":200,"height":200,"fps":24,"start_frame":1,"end_frame":10},
          "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[
              {"name":"فم","parent":-1,"length":0.2,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":0,"y":0}]},
               "anim_angle":{"type":"Val","when":[0],"val":[0.0],"actions":act(json!({"type":"Val","when":[0,10],"val":[0.0,1.0]}))}}]},
            "layers":[mesh("شفة", vec![pt(-0.1,0.0,None), pt(0.1,0.0,None), pt(0.0,-0.1,Some(0.2))]),
              {"type":"SwitchLayer","name":"فم","visible":true,"switch_keys":{"type":"String","when":[0],"val":["مسكّر"],
                "actions":act(json!({"type":"String","when":[0,5],"val":["مسكّر","مفتوح"]}))},
               "layers":[mesh("مسكّر", vec![pt(0.5,0.0,None), pt(0.6,0.0,None), pt(0.55,0.1,None)]),
                         mesh("مفتوح", vec![pt(0.5,0.0,None), pt(0.6,0.0,None), pt(0.55,-0.1,None)])]}]}]});
        let im = import("t", &doc).unwrap();
        let d = &im.doc;
        assert_eq!(d.smart_bones.len(), 1);
        assert_eq!(d.switches.len(), 1);
        let lip = d.layers[0].cells[0].strokes[0].id;
        // بالراحة: الفم مسكّر وبدون إزاحة
        let p = crate::anim::evaluate(d, 0.0);
        assert!(p.stroke_off.get(&lip).is_none());
        assert_eq!(p.switch_sel[0], 0);
        // ندوّر العظمة نص الطريق (t=5): النقطة تنزل نص المسافة والتبديل يصير «مفتوح»
        let mut d2 = d.clone();
        let rest = d2.bones[0].rot;
        d2.tracks.push(Track { target: Target::Bone(d2.bones[0].id), channel: Channel::Rot, keys: vec![key(0.0, rest - 0.5, Interp::Linear)] });
        let p = crate::anim::evaluate(&d2, 0.0);
        let off = p.stroke_off.get(&lip).expect("الشفة تتحرك");
        let dy = off.iter().map(|o| o[1]).fold(0.0f32, f32::max);
        assert!((dy - 10.0).abs() < 1.0, "نزول نص المسافة (20 بكسل كاملة): {dy}");
        assert_eq!(p.switch_sel[0], 1);
        assert!(p.layer_opacity[1] < 0.5 && p.layer_opacity[2] > 0.5);
    }

    /// ساق جاك الحقيقية: ضلعها الطويل لازم يطلع مستقيم، والقديم جان يخنقها
    #[test]
    fn handles_are_measured_from_the_angle_bisector() {
        let y = |x: f64| -x as f32 * 1000.0;
        let pos: Vec<(f32, f32)> = [(0.263, -0.238), (0.276, -0.489), (0.324, -0.481), (0.344, -0.246)].iter().map(|p: &(f64, f64)| (p.0 as f32 * 1000.0, y(p.1))).collect();
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let k = [(0.93, 1.44, -83.0f64, 47.0f64), (0.56, 0.66, -62.0, 10.0), (1.63, 0.5, -19.0, 58.0), (1.16, 0.88, -44.0, 40.0)];
        let cps: Vec<Value> = k.iter().enumerate().map(|(i, v)| json!({"point":i,"segments_on":true,"smoothness":val(0.3),"weight_in":val(v.0),"weight_out":val(v.1),"offset_in":val(v.2.to_radians()),"offset_out":val(v.3.to_radians())})).collect();
        let g = curve_geo(&json!({"closed":true,"points":cps}), &pos, false).unwrap();
        // المقبض الخارج من الركبة يمشي ويا الضلع (الانحراف أقل من 5 درجات)
        let (h, a, b) = (g.h_out[0], pos[0], pos[1]);
        let ang = ((h.1 - a.1).atan2(h.0 - a.0) - (b.1 - a.1).atan2(b.0 - a.0)).to_degrees();
        assert!(ang.abs() < 5.0, "{ang}");
        // عرض الساق بالنص قريب من معدل العرضين فوق وجوه
        let l = segment(&g, 0, &pos, Some(8)).unwrap().2[4].0; let r = segment(&g, 2, &pos, Some(8)).unwrap().2[4].0;
        assert!(r.0 - l.0 > 50.0, "مخنوقة: {}", r.0 - l.0);
    }

    /// ركبة مثنية 90 درجة: المنحني لازم يطلع نفس حساب موهو (نحرك النقاط بالعظام وبعدين نحسب المقابض)
    #[test]
    fn bent_knee_matches_handles_recomputed_after_bones() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let cps: Vec<Value> = (0..6).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.35)})).collect();
        let cv = json!({"closed":true,"points":cps});
        let pos: Vec<(f32, f32)> = vec![(80.0, 100.0), (120.0, 100.0), (118.0, 210.0), (110.0, 300.0), (90.0, 300.0), (82.0, 190.0)];
        let mut d = Document::new("ركبة", 400, 400, 24, 10);
        for (id, y, parent) in [(1001u64, 100.0f32, None), (1002, 200.0, Some(1001u64))] {
            let root = parent.is_none();
            let b = Bone::new(id, "ع", parent, 100.0, if root { y } else { 0.0 }, if root { std::f32::consts::FRAC_PI_2 } else { 0.0 }, 100.0);
            d.bones.push(b);
        }
        let bone = [1001u64, 1001, 1002, 1002, 1002, 1001];
        let pb: Vec<Option<Id>> = bone.iter().map(|b| Some(*b)).collect();
        let g = curve_geo(&cv, &pos, false).unwrap();
        let mut steps = Steps::new();
        let mut ring = vec![]; let mut skin = vec![];
        for s in 0..6 {
            let (a, b, sm) = segment(&g, s, &pos, Some(8)).unwrap();
            steps.insert((0, s), 8);
            for (p, t, o) in sm.iter().take(8) { ring.push(*p); skin.push(skin_bez(pb[a], pb[b], *t, *o).unwrap()); }
        }
        let mut st = stroke(77, &ring, 0xFF000000, 2.0, None, true, 1.0);
        st.skin = Some(skin);
        let mut v = vec![st];
        attach_joints(&mut v, &[Some(g)], &pos, &pb, &steps);
        assert!(v[0].joints.is_some());
        let layer = Layer { bone: None, ..d.layers[0].clone() };
        d.tracks.push(Track { target: Target::Bone(1002), channel: Channel::Rot, keys: vec![Key { frame: 0.0, value: 90f32.to_radians(), interp: Interp::Linear }] });
        let ctx = crate::render::frame_ctx(&d, 0.0);
        let got = crate::render::posed_points(&d, &ctx, &layer, &v[0]);
        let mv: Vec<(f32, f32)> = pos.iter().zip(bone).map(|(p, b)| ctx.skin[d.bone_index(b).unwrap()].apply(p.0, p.1)).collect();
        assert!((mv[3].0 - pos[3].0).abs() > 50.0, "العظمة ما انثنت");
        let want_g = curve_geo(&cv, &mv, false).unwrap();
        let mut plain = v[0].clone(); plain.joints = None;
        let old = crate::render::posed_points(&d, &ctx, &layer, &plain);
        let (mut e, mut eo) = (0.0f32, 0.0f32);
        for s in 0..6 { for (k, w) in segment(&want_g, s, &mv, Some(8)).unwrap().2.iter().take(8).enumerate() {
            let i = s * 8 + k;
            e = e.max((got[i].0 - w.0 .0).hypot(got[i].1 - w.0 .1)); eo = eo.max((old[i].0 - w.0 .0).hypot(old[i].1 - w.0 .1));
        } }
        assert!(e < 0.05, "الفرق عن موهو {e}");
        assert!(eo > 3.0, "الاختبار ما يفرق ({eo})");
    }

    /// أقنعة المجموعة: الراس + اللحية ينجمعون، والحلگ ينطرح، ومجموعة جوّا بوضع «أضف» تنضاف كلها
    #[test]
    fn masks_add_and_subtract_like_moho() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let sq = |name: &str, mode: i64, x0: f64, x1: f64, col: [f64; 3]| {
            let p = [(x0, -0.5), (x1, -0.5), (x1, 0.5), (x0, 0.5)];
            let pts: Vec<Value> = p.iter().map(|p| json!({"position":{"when":[0],"val":[{"x":p.0,"y":p.1}]},"width":val(1.0),"parent":-1})).collect();
            let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
            json!({"type":"MeshLayer","name":name,"visible":true,"masking":mode,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                "shapes":[{"id":1,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},"style":{"fill_color":{"when":[0],"val":[{"r":col[0],"g":col[1],"b":col[2],"a":1.0}]}}}]}})
        };
        let kids = json!([sq("راس", 4, -0.9, -0.3, [1.0, 0.0, 0.0]),
            {"type":"GroupLayer","name":"لحية","visible":true,"masking":4,"group_mask":0,"parent_bone":-1,"layers":[sq("شعر", 0, 0.3, 0.9, [0.0, 1.0, 0.0])]},
            sq("حلگ", 5, 0.5, 0.7, [0.0, 0.0, 0.0]), sq("جلد", 0, -1.0, 1.0, [0.0, 0.0, 1.0])]);
        let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":2,"fps":24},
            "layers":[{"type":"GroupLayer","name":"كل","visible":true,"group_mask":2,"parent_bone":-1,"layers":kids}]});
        let im = import("t", &d).unwrap();
        let b = crate::raster::rasterize(&im.doc, &crate::render::draw_list(&im.doc, 0.0, None), &HashMap::new(), 1.0, true);
        let blue = |x: usize| { let i = (100 * b.w as usize + x) * 4; b.px[i + 2] > 200 && b.px[i] < 60 };
        assert!(blue(40), "جوّا الراس"); assert!(blue(140) && blue(180), "جوّا اللحية");
        assert!(!blue(100), "بين القناعين"); assert!(!blue(160), "الحلگ المطروح");
    }

    /// قلب العظمة المتحرك (flip_v): بالإطار 0 مطفي ومن 1 مشتغل → القندرة الي على يسار الساق تصير على يمينها
    #[test]
    fn animated_bone_flip_mirrors_the_foot() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let bones = json!({"bones":[{"name":"leg","parent":-1,"length":1.0,"strength":0.0,"anim_pos":{"when":[0],"val":[{"x":0.0,"y":0.5}]},
              "anim_angle":val(-std::f64::consts::FRAC_PI_2),"anim_scale":val(1.0),"flip_v":{"when":[0,1],"val":[false,true]}},
            {"name":"foot","parent":0,"length":0.3,"strength":0.0,"anim_pos":{"when":[0],"val":[{"x":1.0,"y":0.0}]},
              "anim_angle":val(-std::f64::consts::FRAC_PI_2),"anim_scale":val(1.0)}]});
        let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":4,"fps":24},
            "layers":[{"type":"BoneLayer","name":"r","visible":true,"parent_bone":-1,"skeleton":bones,"layers":[]}]});
        let im = import("t", &d).unwrap();
        let tip = |f: f32| { let p = crate::anim::evaluate(&im.doc, f); let w = crate::rig::world(&im.doc, &p.locals); crate::rig::bone_segment(&im.doc, &w, 1) };
        let rest = crate::rig::world(&im.doc, &crate::rig::rest_locals(&im.doc));
        let r = crate::rig::bone_segment(&im.doc, &rest, 1);
        assert!(r.1.0 < r.0.0 - 5.0, "البداية لليسار {r:?}");
        for f in [0.0, 1.0, 2.5] { let t = tip(f); assert!(t.1.0 > t.0.0 + 5.0, "بعد القلب لليمين {f} {t:?}"); }
    }

    /// هدف IK ما يقلب الركبة: تبقى بالجهة الي ثنتها المفاتيح حتى لو وضع البداية بالعكس
    #[test]
    fn target_ik_keeps_the_keyed_knee_side() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let two = |a: f64, b: f64| json!({"when":[0,1],"val":[a,b]});
        let xy = |x: f64, y: f64| json!({"when":[0],"val":[{"x":x,"y":y}]});
        for (sgn, flip) in [(1.0, false), (-1.0, false), (1.0, true), (-1.0, true)] {
            let bones = json!({"bones":[
                {"name":"hip","parent":-1,"length":0.2,"strength":0.0,"anim_pos":xy(0.0, 0.7),"anim_angle":val(-std::f64::consts::FRAC_PI_2),"anim_scale":val(1.0),"flip_v":{"when":[0],"val":[flip]}},
                {"name":"thigh","parent":0,"length":0.5,"strength":0.0,"anim_pos":xy(0.2, 0.0),"anim_angle":two(0.2 * sgn, -0.4 * sgn),"anim_scale":val(1.0)},
                {"name":"shin","parent":1,"length":0.5,"strength":0.0,"anim_pos":xy(0.5, 0.0),"anim_angle":two(-0.4 * sgn, 0.8 * sgn),"anim_scale":val(1.0),"target_bone":{"when":[0],"val":[3.0]}},
                {"name":"pin","parent":-1,"length":0.1,"strength":0.0,"anim_pos":xy(0.1, -0.35),"anim_angle":val(0.0),"anim_scale":val(1.0)}]});
            let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":4,"fps":24},
                "layers":[{"type":"BoneLayer","name":"r","visible":true,"parent_bone":-1,"skeleton":bones,"layers":[]}]});
            let im = import("t", &d).unwrap();
            let side = |l: &[crate::anim::Local]| { let w = crate::rig::world(&im.doc, l); let ((ax, ay), _) = crate::rig::bone_segment(&im.doc, &w, 1); let ((bx, by), (cx, cy)) = crate::rig::bone_segment(&im.doc, &w, 2);
                ((bx - ax) * (cy - by) - (by - ay) * (cx - bx), (cx, cy), w[3].apply(0.0, 0.0)) };
            let keyed = side(&crate::anim::evaluate_keys(&im.doc, 0.0).locals).0;
            let (solved, tip, pin) = side(&crate::anim::evaluate(&im.doc, 0.0).locals);
            assert!(keyed.signum() == solved.signum(), "{sgn} {flip}: {keyed} {solved}");
            assert!((tip.0 - pin.0).hypot(tip.1 - pin.1) < 1.0, "الطرف يوصل للهدف {sgn} {flip} {tip:?} {pin:?}");
        }
    }

    /// حدود الدوران بموهو نسبة لزاوية الرسم (حتى لو مخزونة دورة كاملة): الـIK لازم يوصل للهدف بدون ما يرفع الرجل
    #[test]
    fn angle_limits_count_from_the_drawn_angle() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let xy = |x: f64, y: f64| json!({"when":[0],"val":[{"x":x,"y":y}]});
        for turn in [0.0, std::f64::consts::TAU] {
            let bones = json!({"bones":[
                {"name":"hip","parent":-1,"length":0.2,"strength":0.0,"anim_pos":xy(0.0, 0.7),"anim_angle":val(0.0),"anim_scale":val(1.0)},
                {"name":"thigh","parent":0,"length":0.5,"strength":0.0,"anim_pos":xy(0.0, 0.0),"anim_angle":val(-1.6 + turn),"anim_scale":val(1.0),"constraints":true,"min_constraint":-0.5,"max_constraint":0.8},
                {"name":"shin","parent":1,"length":0.5,"strength":0.0,"anim_pos":xy(0.5, 0.0),"anim_angle":val(0.05),"anim_scale":val(1.0),"target_bone":{"when":[0],"val":[3.0]}},
                {"name":"pin","parent":-1,"length":0.1,"strength":0.0,"anim_pos":xy(0.1, -0.2),"anim_angle":val(0.0),"anim_scale":val(1.0)}]});
            let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":4,"fps":24},
                "layers":[{"type":"BoneLayer","name":"r","visible":true,"parent_bone":-1,"skeleton":bones,"layers":[]}]});
            let im = import("t", &d).unwrap();
            let [lo, hi] = im.doc.bones[1].limit.unwrap();
            assert!((im.doc.bones[1].rot - lo - 0.8).abs() < 1e-3 && (hi - im.doc.bones[1].rot - 0.5).abs() < 1e-3);
            let w = crate::rig::world(&im.doc, &crate::anim::evaluate(&im.doc, 0.0).locals);
            let (_, tip) = crate::rig::bone_segment(&im.doc, &w, 2);
            let pin = w[3].apply(0.0, 0.0);
            assert!((tip.0 - pin.0).hypot(tip.1 - pin.1) < 1.0, "{turn}: {tip:?} {pin:?}");
        }
    }

    /// «الزاوية المستقلة»: الساق تدور والقدم تلحق مكانها بس تبقى عدلة، ودورانها هي بنفسها يشتغل عادي
    #[test]
    fn independent_angle_keeps_the_foot_flat() {
        let xy = |x: f64, y: f64| json!({"when":[0],"val":[{"x":x,"y":y}]});
        let two = |a: f64, b: f64| json!({"when":[0,1],"val":[a,b]});
        let h = std::f64::consts::FRAC_PI_2;
        for own in [0.0, 0.3] {
            let bones = json!({"bones":[
                {"name":"shin","parent":-1,"length":0.5,"anim_pos":xy(0.0, 0.5),"anim_angle":two(-h, -h + 0.7),"anim_scale":{"when":[0],"val":[1.0]}},
                {"name":"foot","parent":0,"length":0.3,"anim_pos":xy(0.5, 0.0),"anim_angle":two(h, h + own),"anim_scale":{"when":[0],"val":[1.0]},"fixed_angle":true}]});
            let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":4,"fps":24},
                "layers":[{"type":"BoneLayer","name":"r","visible":true,"parent_bone":-1,"skeleton":bones,"layers":[]}]});
            let im = import("t", &d).unwrap();
            let w = crate::rig::world(&im.doc, &crate::anim::evaluate(&im.doc, 0.0).locals);
            let (a, b) = crate::rig::bone_segment(&im.doc, &w, 1);
            assert!(a.0 > 110.0, "القدم تلحق الساق {a:?}");
            let ang = -(b.1 - a.1).atan2(b.0 - a.0);
            assert!((ang - own as f32).abs() < 1e-3, "زاوية القدم {ang} لازم {own}");
        }
    }

    /// منحنى مقصوص 25%..75%: التعبئة كاملة والخط على النص الأوسط بس
    #[test]
    fn trimmed_curve_draws_part_of_the_outline() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let p = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let pts: Vec<Value> = p.iter().map(|p| json!({"position":{"when":[0],"val":[{"x":p.0,"y":p.1}]},"width":val(1.0),"parent":-1})).collect();
        let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
        let col = |r: f64, g: f64| json!({"when":[0],"val":[{"r":r,"g":g,"b":0.0,"a":1.0}]});
        let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":2,"fps":24},
            "layers":[{"type":"MeshLayer","name":"m","visible":true,"parent_bone":-1,"mesh":{"points":pts,
                "curves":[{"closed":true,"points":cps,"start_percent":val(0.25),"end_percent":val(0.75)}],
                "shapes":[{"id":1,"has_fill":true,"has_outline":true,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},"style":{"line_width":0.04,"fill_color":col(0.0, 1.0),"line_color":col(1.0, 0.0)}}]}}]});
        let im = import("t", &d).unwrap();
        let b = crate::raster::rasterize(&im.doc, &crate::render::draw_list(&im.doc, 0.0, None), &HashMap::new(), 1.0, true);
        let red = |x: usize, y: usize| { let i = (y * b.w as usize + x) * 4; b.px[i] > 180 && b.px[i + 1] < 90 };
        // y بموهو لفوگ: القطعة 0 جوّا، 1 يمين، 2 فوگ، 3 يسار
        assert!(red(150, 100) && red(100, 50), "يمين وفوگ إلهم خط");
        assert!(!red(100, 150) && !red(50, 100), "جوّا ويسار بدون خط");
        let i = (100 * b.w as usize + 100) * 4; assert!(b.px[i + 1] > 200, "التعبئة كاملة");
    }

    fn styled(style: Value, extra: Value) -> crate::raster::Rgba {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let p = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        let pts: Vec<Value> = p.iter().map(|p| json!({"position":{"when":[0],"val":[{"x":p.0,"y":p.1}]},"width":val(1.0),"parent":-1})).collect();
        let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
        let mut sh = json!({"id":1,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},
            "style":{"line_width":0.0,"fill_color":{"when":[0],"val":[{"r":1.0,"g":1.0,"b":1.0,"a":1.0}]},"fill_style":style}});
        for (k, v) in extra.as_object().unwrap() { sh[k] = v.clone(); }
        let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":2,"fps":24},
            "layers":[{"type":"MeshLayer","name":"m","visible":true,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],"shapes":[sh]}}]});
        let im = import("t", &d).unwrap();
        crate::raster::rasterize(&im.doc, &crate::render::draw_list(&im.doc, 0.0, None), &HashMap::new(), 1.0, false)
    }
    fn at(b: &crate::raster::Rgba, x: usize, y: usize) -> [u8; 4] { let i = (y * b.w as usize + x) * 4; [b.px[i], b.px[i + 1], b.px[i + 2], b.px[i + 3]] }

    /// الظل الداخلي: زاوية 180 = النسخة المضيئة تنزاح يسار، فالظل على اليمين بعرض الإزاحة من ارتفاع المشهد
    #[test]
    fn shaded_fill_darkens_the_far_edge() {
        let v = |v: f64| json!({"when":[0],"val":[v]});
        let b = styled(json!({"type":"SS_Shaded","angle":v(std::f64::consts::PI),"offset":v(0.1),"blur":v(0.0),"color":{"when":[0],"val":[{"r":0.0,"g":0.0,"b":0.0,"a":0.5}]}}), json!({}));
        assert!(at(&b, 100, 100)[0] > 250 && at(&b, 126, 100)[0] > 250, "نص الشكل مضيء");
        for x in [134, 146] { let c = at(&b, x, 100); assert!((c[0] as i32 - 127).abs() < 4 && c[3] > 250, "{x}: {c:?}"); }
        assert_eq!(at(&b, 160, 100)[3], 0, "الظل ما يطلع برا");
    }

    /// الحافة الناعمة: نص شفافية على الحد، وتخف لبرا
    #[test]
    fn soft_fill_fades_across_the_edge() {
        let b = styled(json!({"type":"SS_Soft","blur_radius":{"when":[0],"val":[0.03]}}), json!({}));
        let a = |x| at(&b, x, 100)[3] as i32;
        assert!(a(100) > 250 && (a(150) - 122).abs() < 25 && a(155) > 5 && a(155) < 90 && a(185) == 0, "{} {} {}", a(100), a(150), a(155));
    }

    /// عظمة ذكية بطبقة مقلوبة وزاوية 270°: وضع البداية ما يتشوه، و«اسم 2» يشتغل للجهة الثانية، واللون والشفافية يتغيرون
    #[test]
    fn smart_bone_both_sides_color_alpha_and_flipped_layer() {
        let r = 4.712389;
        let v = |x: f64| json!({"when":[0],"val":[x]});
        let act = |n: &str, a: Value, b: Value| json!({"name":n,"pose":{"when":[0,10],"val":[a,b]}});
        let pt = |x: f64, y: f64| json!({"position":{"when":[0],"val":[{"x":x,"y":y}],"actions":[
            act("turn", json!({"x":x,"y":y}), json!({"x":x+0.5,"y":y})), act("turn 2", json!({"x":x,"y":y}), json!({"x":x-0.25,"y":y}))]},"width":v(1.0),"parent":-1});
        let col = |r: f64| json!({"r":r,"g":0.0,"b":0.0,"a":1.0});
        let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":v(0.0)})).collect();
        let mesh = json!({"type":"MeshLayer","name":"box","visible":true,"parent_bone":-1,
            "layer_effects":{"alpha":{"when":[0],"val":[1.0],"actions":[act("turn", json!(1.0), json!(0.5))]}},
            "mesh":{"points":[pt(-0.2,-0.2),pt(0.2,-0.2),pt(0.2,0.2),pt(-0.2,0.2)],"curves":[{"closed":true,"points":cps}],
              "shapes":[{"id":0,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},
                "style":{"line_width":0.0,"fill_color":{"when":[0],"val":[col(1.0)],"actions":[act("turn", col(1.0), col(0.0))]}}}]}});
        for flip in [false, true] {
            let d = json!({"version":1040,"project_data":{"width":400,"height":200,"start_frame":1,"end_frame":2,"fps":24},
                "layers":[{"type":"BoneLayer","name":"rig","visible":true,"parent_bone":-1,"transforms":{"flip_h":{"when":[0],"val":[flip]}},
                  "skeleton":{"bones":[{"name":"turn","parent":-1,"length":0.3,"strength":0.0,"anim_pos":{"when":[0],"val":[{"x":0.0,"y":0.5}]},
                    "anim_angle":{"when":[0],"val":[r],"actions":[act("turn", json!(r), json!(r - 3.0)), act("turn 2", json!(r), json!(r + 3.0))]},"anim_scale":v(1.0)}]},
                  "layers":[mesh]}]});
            let mut doc = import("t", &d).unwrap().doc;
            assert_eq!(doc.smart_bones.len(), 2, "الجهتين");
            let left = |doc: &Document| {
                let c = crate::render::frame_ctx(doc, 0.0);
                let s = &doc.layers[0].cells[0].strokes[0];
                (crate::render::posed_points(doc, &c, &doc.layers[0], s).iter().map(|p| p.0).fold(f32::MAX, f32::min), c.pose.stroke_paint.get(&s.id).map(|p| p[1] >> 16 & 255), c.pose.layer_opacity[0])
            };
            let (x0, p0, a0) = left(&doc);
            assert!((x0 - 180.0).abs() < 1.5 && p0.is_none() && a0 == 1.0, "بداية بدون تشوه {flip}: {x0} {p0:?} {a0}");
            let (rest, m) = (doc.bones[0].rot, if flip { -1.0 } else { 1.0 });
            let ends: Vec<f32> = doc.smart_bones.iter().map(|b| b.curve.last().unwrap()[0]).collect();
            doc.bones[0].rot = rest + (ends[0] - rest) / 2.0;
            let (x1, p1, a1) = left(&doc);
            assert!((x1 - (180.0 + 25.0 * m)).abs() < 1.5 && p1.map_or(false, |c| (c as i32 - 128).abs() < 4) && (a1 - 0.75).abs() < 0.01, "{flip}: {x1} {p1:?} {a1}");
            doc.bones[0].rot = ends[1];
            assert!((left(&doc).0 - (180.0 - 25.0 * m)).abs() < 1.5, "الجهة الثانية {flip}: {}", left(&doc).0);
        }
    }

    /// صورة بموهو: حجم الطبقة وقلبها وعظمتها، والملف القديم بدون عرض مكتوب = ارتفاع المشهد، وكاميرته القديمة = الورقة كلها
    #[test]
    fn image_layer_keeps_scale_flip_bone_and_old_camera() {
        let v = |x: Value| json!({"when":[0],"val":[x]});
        let img = |n: &str, w: Option<f64>, tr: Value, pb: i64| { let mut l = json!({"type":"ImageLayer","name":n,"visible":true,"parent_bone":pb,"image_path":"a.png","transforms":tr}); if let Some(w) = w { l["width"] = json!(w); } l };
        let bone = json!({"name":"b","parent":-1,"length":0.3,"strength":0.0,"anim_pos":v(json!({"x":0.5,"y":0.0})),"anim_angle":v(json!(1.0)),"anim_scale":v(json!(1.0))});
        let d = json!({"version":37,"project_data":{"width":400,"height":200,"start_frame":1,"end_frame":2,"fps":24},
            "animated_values":{"camera_track":v(json!({"x":0.0,"y":0.0,"z":1.7321})),"camera_zoom":v(json!(1.0))},
            "layers":[img("old", None, json!({}), -1), {"type":"BoneLayer","name":"rig","visible":true,"parent_bone":-1,"skeleton":{"bones":[bone]},
                "layers":[img("arm", Some(1.0), json!({"scale":v(json!({"x":2.0,"y":0.5,"z":1.0})),"flip_h":v(json!(true)),"translation":v(json!({"x":0.5,"y":0.2,"z":0.0}))}), 0)]}]});
        let files: HashMap<String, Vec<u8>> = [("a.png".to_string(), crate::raster::encode_png(&crate::raster::Rgba { w: 4, h: 2, px: vec![200; 32] }))].into();
        let im = import_with("t", &d, &files).unwrap();
        let find = |n: &str| im.doc.layers.iter().find(|l| l.name == n).unwrap();
        let p = find("old").image.clone().unwrap();
        assert!((p.x - 200.0).abs() < 0.01 && (p.y - 100.0).abs() < 0.01 && (p.sx - 100.0).abs() < 0.02 && (p.sy - 100.0).abs() < 0.02, "تملّي الورقة: {p:?}");
        // العظمة: ترجيع إحداثيات الصورة للمشهد لازم يطلع نفس مكان موهو
        let (l, p) = (find("arm"), find("arm").image.clone().unwrap());
        let w = crate::rig::world(&im.doc, &crate::rig::rest_locals(&im.doc))[im.doc.bone_index(l.bone.unwrap()).unwrap()];
        let g = w.mul(&crate::geom::Affine::trs(p.x, p.y, p.rot, p.sx, p.sy));
        let want = |x: f32, y: f32| (250.0 - x * 50.0, 80.0 + y * 12.5);
        for (x, y) in [(0.0, 0.0), (2.0, 0.0), (0.0, 1.0)] { let (a, b) = (g.apply(x, y), want(x, y)); assert!((a.0 - b.0).hypot(a.1 - b.1) < 0.05, "{a:?} {b:?}"); }
    }

    /// عظمة هدفها محمول على أبوها: موهو ما يدوّر الأب (كان الكلب كله ينعوج)
    #[test]
    fn target_never_rotates_its_own_carrier() {
        let v = |x: f64| json!({"when":[0],"val":[x]});
        let bone = |n: &str, p: i64, x: f64, y: f64, a: f64, t: f64| json!({"name":n,"parent":p,"length":0.3,"strength":0.0,"anim_pos":{"when":[0],"val":[{"x":x,"y":y}]},"anim_angle":v(a),"anim_scale":v(1.0),"target_bone":v(t)});
        let d = json!({"version":1040,"project_data":{"width":400,"height":200,"start_frame":1,"end_frame":2,"fps":24},
            "layers":[{"type":"BoneLayer","name":"rig","visible":true,"parent_bone":-1,"skeleton":{"bones":[bone("main",-1,0.0,0.0,0.5,-1.0), bone("aim",0,0.1,0.0,0.4,2.0), bone("target",0,0.3,0.25,0.0,-1.0)]},"layers":[
                {"type":"MeshLayer","name":"m","visible":true,"parent_bone":0,"mesh":{"points":[{"position":{"when":[0],"val":[{"x":0.0,"y":0.0}]},"width":v(1.0),"parent":-1},{"position":{"when":[0],"val":[{"x":0.3,"y":0.0}]},"width":v(1.0),"parent":-1}],
                  "curves":[{"closed":false,"points":[{"point":0,"segments_on":true,"smoothness":v(0.0)},{"point":1,"segments_on":true,"smoothness":v(0.0)}]}],
                  "shapes":[{"id":0,"has_fill":false,"has_outline":true,"edges":{"curve":[0],"segment":[0]},"style":{"line_width":0.02,"fill_color":{"when":[0],"val":[{"r":0.0,"g":0.0,"b":0.0,"a":1.0}]},"line_color":{"when":[0],"val":[{"r":0.0,"g":0.0,"b":0.0,"a":1.0}]}}}]}}]}]});
        let doc = import("t", &d).unwrap().doc;
        let c = crate::render::frame_ctx(&doc, 0.0);
        assert!((c.pose.locals[0].rot - doc.bones[0].rot).abs() < 1e-4, "الأب ثابت");
        let (o, t) = ((c.world[1].tx, c.world[1].ty), (c.world[2].tx, c.world[2].ty));
        let tip = c.world[1].apply(10.0, 0.0);
        let cross = (tip.0 - o.0) * (t.1 - o.1) - (tip.1 - o.1) * (t.0 - o.0);
        assert!(cross.abs() < 0.5 && (tip.0 - o.0) * (t.0 - o.0) + (tip.1 - o.1) * (t.1 - o.1) > 0.0, "العظمة تأشر على هدفها");
    }

    /// مقبض التدرج: زاوية صفر = لفوق، والإزاحة بمحاور الشكل نفسها (انقاس من معاينات موهو: سما المطار وسقف الصف)
    #[test]
    fn gradient_handle_goes_bottom_to_top() {
        let v = |v: f64| json!({"when":[0],"val":[v]});
        let stop = |l: f64, r: f64, b: f64| json!({"location":v(l),"color":{"when":[0],"val":[{"r":r,"g":0.0,"b":b,"a":1.0}]}});
        let b = styled(json!({"type":"SS_Gradient2","gradient_type":0,"gradients":[stop(0.0, 1.0, 0.0), stop(1.0, 0.0, 1.0)]}),
            json!({"effect_scale":v(2.0),"effect_rotation":v(0.0),"effect_offset":{"when":[0],"val":[{"x":0.0,"y":-0.5}]}}));
        let (t, m, d) = (at(&b, 100, 146), at(&b, 100, 100), at(&b, 100, 54));
        assert!(t[0] > 235 && t[2] < 20 && d[2] > 235 && d[0] < 20 && (m[0] as i32 - 127).abs() < 6, "{t:?} {m:?} {d:?}");
    }

    /// قناع بدون خطوطه: المقنّع ما يغطي الخط الخارجي للقناع، وبدون الخاصية يغطيه
    #[test]
    fn mask_can_leave_its_outline_visible() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let sq = |name: &str, mode: i64, r: f64, ex: bool, w: f64, red: f64| {
            let p = [(-r, -r), (r, -r), (r, r), (-r, r)];
            let pts: Vec<Value> = p.iter().map(|p| json!({"position":{"when":[0],"val":[{"x":p.0,"y":p.1}]},"width":val(1.0),"parent":-1})).collect();
            let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
            json!({"type":"MeshLayer","name":name,"visible":true,"masking":mode,"exclude_lines_from_mask":ex,"parent_bone":-1,"mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                "shapes":[{"id":1,"has_fill":true,"has_outline":w > 0.0,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},"style":{"line_width":w,
                    "line_color":{"when":[0],"val":[{"r":0.0,"g":0.0,"b":0.0,"a":1.0}]},"fill_color":{"when":[0],"val":[{"r":red,"g":1.0 - red,"b":0.0,"a":1.0}]}}}]}})
        };
        for ex in [true, false] {
            let kids = json!([sq("عين", 2, 0.5, ex, 0.1, 1.0), sq("بؤبؤ", 0, 0.9, false, 0.0, 0.0)]);
            let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":2,"fps":24},
                "layers":[{"type":"GroupLayer","name":"كل","visible":true,"group_mask":2,"parent_bone":-1,"layers":kids}]});
            let doc = import("t", &d).unwrap().doc;
            let b = crate::raster::rasterize(&doc, &crate::render::draw_list(&doc, 1.0, None), &Default::default(), 1.0, false);
            assert_eq!(at(&b, 100, 100), [0, 255, 0, 255]);
            for x in [143, 153] { assert_eq!(at(&b, x, 100), if ex { [0, 0, 0, 255] } else { [0, 255, 0, 255] }, "{x} exclude={ex}"); }
        }
    }

    #[test]
    fn text_layer_becomes_its_letter_shapes() {
        let val = |v: f64| json!({"when":[0],"val":[v]});
        let p = [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)];
        let pts: Vec<Value> = p.iter().map(|p| json!({"position":{"when":[0],"val":[{"x":p.0,"y":p.1}]},"width":val(1.0),"parent":-1})).collect();
        let cps: Vec<Value> = (0..4).map(|i| json!({"point":i,"segments_on":true,"smoothness":val(0.0)})).collect();
        let d = json!({"version":1040,"project_data":{"width":200,"height":200,"start_frame":1,"end_frame":2,"fps":24,"back_color":{"r":30,"g":31,"b":32,"a":255}},
            "layers":[{"type":"GroupLayer","name":"g","visible":true,"parent_bone":-1,"layers":[{"type":"TextLayer","name":"مرحبا","text":"مرحبا","visible":true,"parent_bone":-1,
                "transforms":{"translation":{"when":[0],"val":[{"x":0.5,"y":0.0,"z":0.0}]}},
                "mesh_layer":{"type":"MeshLayer","mesh":{"points":pts,"curves":[{"closed":true,"points":cps}],
                    "shapes":[{"id":1,"has_fill":true,"has_outline":false,"edges":{"curve":[0,0,0,0],"segment":[0,1,2,3]},"style":{"fill_color":{"when":[0],"val":[{"r":1.0,"g":0.0,"b":0.0,"a":1.0}]}}}]}}}]}]});
        let doc = import("t", &d).unwrap().doc;
        assert_eq!(doc.background, 0xFF1E_1F20);
        assert_eq!(doc.layers.iter().filter(|l| l.name == "مرحبا").count(), 1);
        let b = crate::raster::rasterize(&doc, &crate::render::draw_list(&doc, 1.0, None), &Default::default(), 1.0, false);
        assert_eq!((at(&b, 150, 100), at(&b, 100, 100)[3]), ([255, 0, 0, 255], 0));
    }
}
