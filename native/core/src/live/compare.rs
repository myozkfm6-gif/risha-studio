//! مقارنة حقيقية بين الأصل والنتيجة: لون، حدود (Canny)، وظل الشكل. كل رقم إله معنى محدد.
use super::*;

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Score { /// متوسط فرق اللون ΔE (أقل من 2 ما ينشاف)
    pub delta: f32, /// نسبة البكسلات الي لونها مطابق (ΔE < 6)
    pub color: f32, /// تطابق الحدود: متوسط توافقي للي انلگى والي زايد، بسماحية بكسل ونص
    pub edges: f32, /// تطابق ظل الشخصية: التقاطع على الاتحاد
    pub shape: f32 }

/// حواف Canny: غاوسي، تدرج Sobel، أعلى نقطة باتجاه التدرج، وعتبتين.
pub fn canny(l: &[f32], w: usize, h: usize, lo: f32, hi: f32) -> Vec<bool> {
    let b = { let k = [0.06f32, 0.24, 0.4, 0.24, 0.06]; let mut t = vec![0.0; w * h]; for y in 0..h { for x in 0..w { t[y * w + x] = (0..5).map(|q| k[q] * l[y * w + (x + q).saturating_sub(2).min(w - 1)]).sum(); } } let mut o = vec![0.0; w * h]; for y in 0..h { for x in 0..w { o[y * w + x] = (0..5).map(|q| k[q] * t[(y + q).saturating_sub(2).min(h - 1) * w + x]).sum(); } } o };
    let mut g = vec![(0.0f32, 0.0f32, 0.0f32); w * h]; for y in 1..h - 1 { for x in 1..w - 1 { let p = |a: usize, c: usize| b[c * w + a]; let gx = p(x + 1, y - 1) + 2.0 * p(x + 1, y) + p(x + 1, y + 1) - p(x - 1, y - 1) - 2.0 * p(x - 1, y) - p(x - 1, y + 1); let gy = p(x - 1, y + 1) + 2.0 * p(x, y + 1) + p(x + 1, y + 1) - p(x - 1, y - 1) - 2.0 * p(x, y - 1) - p(x + 1, y - 1); g[y * w + x] = (gx, gy, gx.hypot(gy)); } }
    let mut k = vec![0u8; w * h]; let mut q = vec![]; for y in 1..h - 1 { for x in 1..w - 1 { let i = y * w + x; let (gx, gy, m) = g[i]; if m < lo { continue; } let (dx, dy) = if gx.abs() > gy.abs() * 2.4 { (1, 0) } else if gy.abs() > gx.abs() * 2.4 { (0, 1) } else if gx * gy > 0.0 { (1, 1) } else { (1, -1i64) }; let j = |s: i64| (i as i64 + s * (dx + dy * w as i64)) as usize; if m >= g[j(1)].2 && m > g[j(-1)].2 { k[i] = 1; if m > hi { k[i] = 2; q.push(i); } } } }
    while let Some(i) = q.pop() { for (dx, dy) in segment::N8 { let j = (i as i64 + dx as i64 + dy as i64 * w as i64) as usize; if j < w * h && k[j] == 1 { k[j] = 2; q.push(j); } } }
    k.into_iter().map(|v| v == 2).collect()
}

pub fn score(a: &[[f32; 3]], b: &[[f32; 3]], w: usize, h: usize, bg: Option<[f32; 3]>) -> Score {
    let n = w * h; let (mut sum, mut same) = (0.0f64, 0usize); let fig = |c: &[f32; 3]| bg.is_none_or(|b| de(c, &b) > 8.0); let (mut both, mut any) = (0usize, 0usize);
    let mut cnt = 0usize;
    for i in 0..n { let (x, y) = (fig(&a[i]), fig(&b[i])); if x || y { any += 1; if x && y { both += 1; } } // الخلفية الفاضية ما نحسبها حتى ما ترفع الرقم
        if x || y || bg.is_none() { let d = de(&a[i], &b[i]); sum += d as f64; same += (d < 6.0) as usize; cnt += 1; } }
    let l = |v: &[[f32; 3]]| v.iter().map(|c| c[0]).collect::<Vec<f32>>(); let (ea, eb) = (canny(&l(a), w, h, 20.0, 50.0), canny(&l(b), w, h, 20.0, 50.0));
    let hit = |e: &[bool], o: &[bool]| { let d = ink::dist(&o.iter().map(|x| !x).collect::<Vec<_>>(), w, h); let (mut t, mut k) = (0usize, 0usize); for i in 0..n { if e[i] { t += 1; k += (d[i] <= 1.5) as usize; } } if t == 0 { 1.0 } else { k as f32 / t as f32 } };
    let (r, p) = (hit(&ea, &eb), hit(&eb, &ea));
    Score { delta: (sum / cnt.max(1) as f64) as f32, color: same as f32 / cnt.max(1) as f32, edges: 2.0 * r * p / (r + p).max(1e-6), shape: both as f32 / any.max(1) as f32 }
}

/// صورة مرسومة ← Lab بحجم العمل.
pub fn view(img: &crate::raster::Rgba, w: usize, h: usize) -> Vec<[f32; 3]> {
    let (iw, ih) = (img.w as usize, img.h as usize); (0..w * h).map(|i| { let (x, y) = ((i % w).min(iw - 1), (i / w).min(ih - 1)); let p = &img.px[(y * iw + x) * 4..]; lab([p[0] as f32, p[1] as f32, p[2] as f32]) }).collect()
}
