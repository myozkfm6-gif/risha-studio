//! راسم المعالج (CPU) لقائمة الرسم نفسها التي ترسمها الواجهة.
//! يُستخدم: (1) احتياطاً عندما لا يتوفر مسار GPU، (2) في البوت والسيرفر، (3) في اختبارات تطابق التصدير.
//! المضلعات تُملأ بقاعدة الالتفاف غير الصفري مع تنعيم حواف (4 خطوط فرعية لكل صف وتغطية أفقية كسرية).
//! الطبقات تُركّب كوحدة: طبقة مؤقتة ثم دمج بالشفافية ووضع الدمج — مثل الواجهة تماماً.
use crate::geom::Fcmp;
use crate::model::Document;
use crate::render::{ITEM_IMAGE, ITEM_LAYER, ITEM_POLY};
use std::collections::HashMap;

/// صورة RGBA غير مضروبة مسبقاً بالشفافية.
#[derive(Clone)]
pub struct Rgba {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// لوحة عمل بقيم مضروبة مسبقاً (premultiplied) لتركيب صحيح.
struct Buf {
    w: usize,
    h: usize,
    c: Vec<[f32; 4]>,
}

impl Buf {
    fn new(w: usize, h: usize) -> Buf {
        Buf { w, h, c: vec![[0.0; 4]; w * h] }
    }
}

const SUB: usize = 4;

/// ضبابية صندوقية مكررة 3 مرات (تقارب الغاوسية) على كل القنوات.
fn blur_buf(b: &mut Buf, r: f32) {
    let r = r.min(b.w.max(b.h) as f32 * 4.0).round() as isize; // أكبر من هذا ما يفرق بالعين، ورقم فاسد يعلّق الجهاز
    if r < 1 { return; }
    let (w, h) = (b.w as isize, b.h as isize);
    let mut tmp = vec![[0.0f32; 4]; b.c.len()];
    for _ in 0..3 {
        for (pass, (n, m)) in [(w, h), (h, w)].into_iter().enumerate() {
            for j in 0..m {
                let idx = |i: isize| -> usize { if pass == 0 { (j * w + i) as usize } else { (i * w + j) as usize } };
                let mut acc = [0.0f32; 4];
                for i in -r..=r { let v = b.c[idx(i.clamp(0, n - 1))]; for k in 0..4 { acc[k] += v[k]; } }
                let d = (2 * r + 1) as f32;
                for i in 0..n {
                    let t = &mut tmp[idx(i)]; for k in 0..4 { t[k] = acc[k] / d; }
                    let add = b.c[idx((i + r + 1).min(n - 1))]; let sub = b.c[idx((i - r).max(0))];
                    for k in 0..4 { acc[k] += add[k] - sub[k]; }
                }
            }
            std::mem::swap(&mut b.c, &mut tmp);
        }
    }
}

/// ظل/توهج: يأخذ شفافية الطبقة، يزيحها ويضببها ويلوّنها، ثم يحط الطبقة فوقه.
fn under_glow(b: &mut Buf, dx: f32, dy: f32, r: f32, col: [f32; 4], strength: f32) {
    let mut g = Buf::new(b.w, b.h);
    let (ox, oy) = (dx.round() as isize, dy.round() as isize);
    for y in 0..b.h as isize { for x in 0..b.w as isize {
        let (sx, sy) = (x - ox, y - oy);
        if sx < 0 || sy < 0 || sx >= b.w as isize || sy >= b.h as isize { continue; }
        let a = b.c[(sy as usize) * b.w + sx as usize][3];
        g.c[(y as usize) * b.w + x as usize] = [a, a, a, a];
    } }
    blur_buf(&mut g, r);
    for (d, s) in b.c.iter_mut().zip(&g.c) {
        let ga = (s[3] * strength).min(1.0);
        let k = 1.0 - d[3];
        for i in 0..4 { d[i] += col[i] * ga * k; }
    }
}

fn adjust_buf(b: &mut Buf, br: f32, ct: f32, sat: f32, hue: f32) {
    let (c, s) = (hue.to_radians().cos(), hue.to_radians().sin());
    // دوران اللون حول محور الرمادي
    let m = [
        [0.213 + c * 0.787 - s * 0.213, 0.715 - c * 0.715 - s * 0.715, 0.072 - c * 0.072 + s * 0.928],
        [0.213 - c * 0.213 + s * 0.143, 0.715 + c * 0.285 + s * 0.140, 0.072 - c * 0.072 - s * 0.283],
        [0.213 - c * 0.213 - s * 0.787, 0.715 - c * 0.715 + s * 0.715, 0.072 + c * 0.928 + s * 0.072],
    ];
    for p in b.c.iter_mut() {
        let a = p[3]; if a <= 0.0 { continue; }
        let mut v = [p[0] / a, p[1] / a, p[2] / a];
        if hue != 0.0 { let o = v; for i in 0..3 { v[i] = m[i][0] * o[0] + m[i][1] * o[1] + m[i][2] * o[2]; } }
        let l = 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2];
        for i in 0..3 {
            let mut x = l + (v[i] - l) * (1.0 + sat);
            x = (x - 0.5) * (1.0 + ct) + 0.5 + br;
            p[i] = x.clamp(0.0, 1.0) * a;
        }
    }
}

fn motion_blur(b: &mut Buf, angle: f32, len: f32) {
    let n = (len.abs().round() as i32).clamp(1, 200);
    if n < 2 { return; }
    let (dx, dy) = (angle.to_radians().cos(), angle.to_radians().sin());
    let src = b.c.clone();
    let (w, h) = (b.w as i32, b.h as i32);
    for y in 0..h { for x in 0..w {
        let mut acc = [0.0f32; 4];
        for k in 0..n {
            let t = k as f32 - (n - 1) as f32 / 2.0;
            let sx = (x as f32 + dx * t).round() as i32; let sy = (y as f32 + dy * t).round() as i32;
            if sx < 0 || sy < 0 || sx >= w || sy >= h { continue; }
            let v = src[(sy * w + sx) as usize]; for i in 0..4 { acc[i] += v[i]; }
        }
        let d = n as f32; b.c[(y * w + x) as usize] = [acc[0] / d, acc[1] / d, acc[2] / d, acc[3] / d];
    } }
}

fn pixelate(b: &mut Buf, size: f32) {
    let s = (size.round() as usize).max(1);
    if s < 2 { return; }
    for by in (0..b.h).step_by(s) { for bx in (0..b.w).step_by(s) {
        let mut acc = [0.0f32; 4]; let mut n = 0.0;
        for y in by..(by + s).min(b.h) { for x in bx..(bx + s).min(b.w) { let v = b.c[y * b.w + x]; for i in 0..4 { acc[i] += v[i]; } n += 1.0; } }
        let v = [acc[0] / n, acc[1] / n, acc[2] / n, acc[3] / n];
        for y in by..(by + s).min(b.h) { for x in bx..(bx + s).min(b.w) { b.c[y * b.w + x] = v; } }
    } }
}

/// مركز خلية التبلور (gx, gy): نقطة عشوائية ثابتة داخل مربع الشبكة. نفس المعادلة بالعارض.
pub fn crystal_seed(gx: i32, gy: i32, s: f32) -> (f32, f32) {
    let mut h = (gx as u32).wrapping_mul(73856093) ^ (gy as u32).wrapping_mul(19349663) ^ 0x5bd1e995;
    h ^= h >> 13; h = h.wrapping_mul(0x5bd1e995); h ^= h >> 15;
    let fx = (h & 0xFFFF) as f32 / 65535.0; let fy = (h >> 16) as f32 / 65535.0;
    ((gx as f32 + 0.15 + 0.7 * fx) * s, (gy as f32 + 0.15 + 0.7 * fy) * s)
}

fn crystallize(b: &mut Buf, size: f32) {
    let s = size.max(2.0); let src = b.c.clone(); let (w, h) = (b.w as i32, b.h as i32);
    for y in 0..h { for x in 0..w {
        let (gx, gy) = ((x as f32 / s).floor() as i32, (y as f32 / s).floor() as i32);
        let mut best = (f32::MAX, 0.0, 0.0);
        for oy in -1..=1 { for ox in -1..=1 {
            let (cx, cy) = crystal_seed(gx + ox, gy + oy, s);
            let d = (cx - x as f32).powi(2) + (cy - y as f32).powi(2);
            if d < best.0 { best = (d, cx, cy); }
        } }
        let (sx, sy) = ((best.1 as i32).clamp(0, w - 1), (best.2 as i32).clamp(0, h - 1));
        b.c[(y * w + x) as usize] = src[(sy * w + sx) as usize];
    } }
}

fn posterize(b: &mut Buf, levels: f32) {
    let n = levels.round().clamp(2.0, 64.0) - 1.0;
    for p in b.c.iter_mut() {
        if p[3] <= 0.0 { continue; }
        for i in 0..3 { let v = (p[i] / p[3]).clamp(0.0, 1.0); p[i] = (v * n).round() / n * p[3]; }
    }
}

/// عناصر وهج العدسة: (موضع على الخط 0=المصدر 1=الجهة المقابلة، نسبة الحجم، الشدة، اللون). نفس القائمة بالعارض.
pub const FLARE: [(f32, f32, f32, u32); 7] = [
    (0.0, 1.0, 0.9, 0xFFFFF1C8), (0.0, 0.35, 1.0, 0xFFFFFFFF), (0.35, 0.18, 0.35, 0xFF8FD3FF),
    (0.55, 0.10, 0.4, 0xFFFFC36B), (0.8, 0.28, 0.22, 0xFFB28CFF), (1.0, 0.16, 0.3, 0xFF7CFFB2), (1.25, 0.4, 0.15, 0xFFFF9A9A),
];

fn add_disc(b: &mut Buf, cx: f32, cy: f32, r: f32, col: u32, a: f32) {
    if r < 0.5 { return; }
    let c = [((col >> 16) & 255) as f32 / 255.0, ((col >> 8) & 255) as f32 / 255.0, (col & 255) as f32 / 255.0];
    let (x0, x1) = (((cx - r).floor().max(0.0)) as usize, ((cx + r).ceil().max(0.0) as usize).min(b.w));
    let (y0, y1) = (((cy - r).floor().max(0.0)) as usize, ((cy + r).ceil().max(0.0) as usize).min(b.h));
    for y in y0..y1 { for x in x0..x1 {
        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / r;
        if d >= 1.0 { continue; }
        let k = a * (1.0 - d) * (1.0 - d);
        let p = &mut b.c[y * b.w + x];
        for i in 0..3 { p[i] = (p[i] + c[i] * k).min(1.0); }
        p[3] = (p[3] + k).min(1.0);
        for i in 0..3 { p[i] = p[i].min(p[3]); }
    } }
}

fn lens_flare(b: &mut Buf, x: f32, y: f32, size: f32, strength: f32) {
    let (cx, cy) = (b.w as f32 / 2.0, b.h as f32 / 2.0);
    for (t, rk, a, col) in FLARE {
        // النقطة على الخط من المصدر للجهة المقابلة من المنتصف
        add_disc(b, x + 2.0 * (cx - x) * t, y + 2.0 * (cy - y) * t, size * rk, col, a * strength);
    }
}

fn rainbow(b: &mut Buf, cx: f32, cy: f32, r: f32, w: f32, op: f32) {
    let w = w.max(1.0);
    for y in 0..b.h { for x in 0..b.w {
        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
        let t = (d - (r - w / 2.0)) / w;
        if !(0.0..1.0).contains(&t) { continue; }
        // من البنفسجي (جوه) للأحمر (برّه)
        let hue = (1.0 - t) * 270.0;
        let (rr, gg, bb) = hsv(hue, 0.85, 1.0);
        let a = op * (std::f32::consts::PI * t).sin();
        let p = &mut b.c[y * b.w + x];
        p[0] = rr * a + p[0] * (1.0 - a); p[1] = gg * a + p[1] * (1.0 - a); p[2] = bb * a + p[2] * (1.0 - a); p[3] = a + p[3] * (1.0 - a);
    } }
}

fn hsv(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let c = v * s; let hp = (h / 60.0) % 6.0; let x = c * (1.0 - ((hp % 2.0) - 1.0).abs()); let m = v - c;
    let (r, g, b) = match hp as i32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    (r + m, g + m, b + m)
}

fn wave(b: &mut Buf, amp: f32, len: f32, phase: f32) {
    let len = len.max(2.0); let src = b.c.clone(); let w = b.w as i32;
    for y in 0..b.h {
        let dx = (amp * ((y as f32 / len + phase) * std::f32::consts::TAU).sin()).round() as i32;
        for x in 0..w { let sx = x - dx; b.c[y * b.w + x as usize] = if sx >= 0 && sx < w { src[y * b.w + sx as usize] } else { [0.0; 4] }; }
    }
}

fn noise(b: &mut Buf, amount: f32, mono: bool, seed: f32) {
    let mut s = 0x9E3779B9u32 ^ (seed as u32).wrapping_mul(2654435761);
    let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s as f32 / u32::MAX as f32) * 2.0 - 1.0 };
    for p in b.c.iter_mut() {
        if p[3] <= 0.0 { continue; }
        let n = rnd() * amount * p[3];
        if mono { for i in 0..3 { p[i] = (p[i] + n).clamp(0.0, p[3]); } } else { for i in 0..3 { p[i] = (p[i] + rnd() * amount * p[3]).clamp(0.0, p[3]); } }
    }
}

fn chroma_key(b: &mut Buf, hi: f32, lo: f32, tol: f32, soft: f32) {
    let c = ((hi as u32) << 16) | (lo as u32 & 0xFFFF);
    let k = [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0];
    let (tol, soft) = (tol.max(0.0), soft.max(1e-3));
    for p in b.c.iter_mut() {
        if p[3] <= 0.0 { continue; }
        let un = [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
        let d = ((un[0] - k[0]).powi(2) + (un[1] - k[1]).powi(2) + (un[2] - k[2]).powi(2)).sqrt() / 3f32.sqrt();
        let a = ((d - tol) / soft).clamp(0.0, 1.0);
        if a < 1.0 { for i in 0..4 { p[i] *= a; } }
    }
}

fn apply_fx(b: &mut Buf, fx: &[f32], scale: f32) {
    for e in fx.chunks(7) {
        match e[0] as i32 {
            1 => under_glow(b, e[1] * scale, e[2] * scale, e[3] * scale, argb(e[4], e[5], 1.0), 1.0),
            2 => under_glow(b, 0.0, 0.0, e[1] * scale, argb(e[4], e[5], 1.0), e[2] * 2.0),
            3 => blur_buf(b, e[1] * scale),
            4 => adjust_buf(b, e[1], e[2], e[3], e[4]),
            5 => motion_blur(b, e[1], e[2] * scale),
            6 => pixelate(b, e[1] * scale),
            10 => crystallize(b, e[1] * scale),
            11 => posterize(b, e[1]),
            12 => lens_flare(b, e[1] * scale, e[2] * scale, e[3] * scale, e[4]),
            13 => rainbow(b, e[1] * scale, e[2] * scale, e[3] * scale, e[4] * scale, e[5]),
            7 => wave(b, e[1] * scale, e[2] * scale, e[3]),
            8 => noise(b, e[1], e[2] > 0.5, e[3]),
            9 => chroma_key(b, e[1], e[2], e[3], e[4]),
            _ => {}
        }
    }
}

/// تعبئة مضلع بتغطية منعّمة. `m` تحويل إلى البكسلات.
fn fill_poly(buf: &mut Buf, pts: &[(f32, f32)], col: [f32; 4]) {
    if pts.len() < 3 {
        return;
    }
    let (mut y0, mut y1) = (f32::MAX, f32::MIN);
    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
    for &(x, y) in pts {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        y0 = y0.min(y);
        y1 = y1.max(y);
        x0 = x0.min(x);
        x1 = x1.max(x);
    }
    let ys = (y0.floor().max(0.0)) as usize;
    let ye = (y1.ceil().min(buf.h as f32)) as usize;
    let xs = (x0.floor().max(0.0)) as usize;
    let xe = (x1.ceil().min(buf.w as f32)) as usize;
    if ys >= ye || xs >= xe {
        return;
    }
    let mut cov = vec![0.0f32; xe - xs + 2];
    let mut cross: Vec<(f32, i32)> = Vec::with_capacity(16);
    for py in ys..ye {
        for v in cov.iter_mut() {
            *v = 0.0;
        }
        for s in 0..SUB {
            let sy = py as f32 + (s as f32 + 0.5) / SUB as f32;
            cross.clear();
            let n = pts.len();
            for i in 0..n {
                let (ax, ay) = pts[i];
                let (bx, by) = pts[(i + 1) % n];
                if (ay <= sy && by > sy) || (by <= sy && ay > sy) {
                    let t = (sy - ay) / (by - ay);
                    cross.push((ax + t * (bx - ax), if by > ay { 1 } else { -1 }));
                }
            }
            if cross.len() < 2 {
                continue;
            }
            cross.sort_by(|a, b| a.0.fcmp(&b.0));
            let mut wind = 0;
            for k in 0..cross.len() - 1 {
                wind += cross[k].1;
                if wind == 0 {
                    continue;
                }
                let a = cross[k].0.max(xs as f32);
                let b = cross[k + 1].0.min(xe as f32);
                if b <= a {
                    continue;
                }
                let w = 1.0 / SUB as f32;
                let ia = a.floor() as usize;
                let ib = b.floor() as usize;
                if ia == ib {
                    cov[ia - xs] += (b - a) * w;
                } else {
                    cov[ia - xs] += ((ia + 1) as f32 - a) * w;
                    for x in ia + 1..ib {
                        cov[x - xs] += w;
                    }
                    if ib < xe {
                        cov[ib - xs] += (b - ib as f32) * w;
                    }
                }
            }
        }
        let row = py * buf.w;
        for x in xs..xe {
            let c = cov[x - xs].min(1.0);
            if c <= 0.0 {
                continue;
            }
            let d = &mut buf.c[row + x];
            let sa = col[3] * c;
            let k = 1.0 - sa;
            d[0] = col[0] * c + d[0] * k;
            d[1] = col[1] * c + d[1] * k;
            d[2] = col[2] * c + d[2] * k;
            d[3] = sa + d[3] * k;
        }
    }
}

fn sample(img: &Rgba, r: [f32; 4], u: f32, v: f32) -> [f32; 4] {
    // إحداثيات داخل المنطقة، مع تثبيت الحواف حتى لا يتسرّب جار المنطقة في الأطلس.
    let x = (r[0] + u - 0.5).clamp(r[0], r[0] + r[2] - 1.0);
    let y = (r[1] + v - 0.5).clamp(r[1], r[1] + r[3] - 1.0);
    let x0 = x.floor().max(0.0) as u32;
    let y0 = y.floor().max(0.0) as u32;
    let x1 = (x0 + 1).min(img.w - 1).min((r[0] + r[2]) as u32 - 1);
    let y1 = (y0 + 1).min(img.h - 1).min((r[1] + r[3]) as u32 - 1);
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let px = |x: u32, y: u32| -> [f32; 4] {
        let i = ((y.min(img.h - 1) * img.w + x.min(img.w - 1)) * 4) as usize;
        let a = img.px[i + 3] as f32 / 255.0;
        [img.px[i] as f32 / 255.0 * a, img.px[i + 1] as f32 / 255.0 * a, img.px[i + 2] as f32 / 255.0 * a, a]
    };
    let (p00, p10, p01, p11) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    let mut o = [0.0; 4];
    for k in 0..4 {
        o[k] = (p00[k] * (1.0 - fx) + p10[k] * fx) * (1.0 - fy) + (p01[k] * (1.0 - fx) + p11[k] * fx) * fy;
    }
    o
}

fn draw_image(buf: &mut Buf, img: &Rgba, r: [f32; 4], m: [f32; 6]) {
    let [a, b, c, d, tx, ty] = m;
    let det = a * d - b * c;
    if det.abs() < 1e-9 || r[2] < 1.0 || r[3] < 1.0 {
        return;
    }
    let corners = [(0.0, 0.0), (r[2], 0.0), (0.0, r[3]), (r[2], r[3])];
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (u, v) in corners {
        let x = a * u + c * v + tx;
        let y = b * u + d * v + ty;
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    let xs = x0.floor().max(0.0) as usize;
    let ys = y0.floor().max(0.0) as usize;
    let xe = (x1.ceil().min(buf.w as f32)).max(0.0) as usize;
    let ye = (y1.ceil().min(buf.h as f32)).max(0.0) as usize;
    let (ia, ib, ic, id) = (d / det, -b / det, -c / det, a / det);
    for py in ys..ye {
        for px in xs..xe {
            let (sx, sy) = (px as f32 + 0.5 - tx, py as f32 + 0.5 - ty);
            let u = ia * sx + ic * sy;
            let v = ib * sx + id * sy;
            if u < 0.0 || v < 0.0 || u >= r[2] || v >= r[3] {
                continue;
            }
            let s = sample(img, r, u, v);
            if s[3] <= 0.0 {
                continue;
            }
            let dpx = &mut buf.c[py * buf.w + px];
            let k = 1.0 - s[3];
            for i in 0..4 {
                dpx[i] = s[i] + dpx[i] * k;
            }
        }
    }
}

/// مثلث من الصورة (uv بإحداثيات المنطقة) لمثلث على الشاشة.
fn draw_tri(buf: &mut Buf, img: &Rgba, r: [f32; 4], uv: [(f32, f32); 3], p: [(f32, f32); 3]) {
    let det = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if det.abs() < 1e-6 { return; }
    let xs = p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let ys = p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor().max(0.0) as usize;
    let xe = (p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil().min(buf.w as f32)).max(0.0) as usize;
    let ye = (p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil().min(buf.h as f32)).max(0.0) as usize;
    for py in ys..ye { for px in xs..xe {
        let (x, y) = (px as f32 + 0.5, py as f32 + 0.5);
        let l1 = ((x - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (y - p[0].1)) / det;
        let l2 = ((p[1].0 - p[0].0) * (y - p[0].1) - (x - p[0].0) * (p[1].1 - p[0].1)) / det;
        let l0 = 1.0 - l1 - l2;
        let e = -1e-4;
        if l0 < e || l1 < e || l2 < e { continue; }
        let u = (l0 * uv[0].0 + l1 * uv[1].0 + l2 * uv[2].0).clamp(0.0, r[2] - 0.001);
        let v = (l0 * uv[0].1 + l1 * uv[1].1 + l2 * uv[2].1).clamp(0.0, r[3] - 0.001);
        let s = sample(img, r, u, v);
        if s[3] <= 0.0 { continue; }
        let d = &mut buf.c[py * buf.w + px]; let k = 1.0 - s[3];
        for i in 0..4 { d[i] = s[i] + d[i] * k; }
    } }
}

fn composite(dst: &mut Buf, src: &Buf, opacity: f32, blend: u32) {
    for (d, s) in dst.c.iter_mut().zip(&src.c) {
        let sa = s[3] * opacity;
        if sa <= 0.0 {
            continue;
        }
        let sc = [s[0] * opacity, s[1] * opacity, s[2] * opacity];
        let da = d[3];
        if blend == 3 {
            // إضافة: يجمع ويقص
            for i in 0..3 { d[i] = (sc[i] + d[i]).min(1.0); }
            d[3] = (sa + da).min(1.0);
            continue;
        }
        if blend == 0 || da <= 0.0 {
            for i in 0..3 { d[i] = sc[i] + d[i] * (1.0 - sa); }
            d[3] = sa + da * (1.0 - sa);
            continue;
        }
        // صيغة W3C: الناتج = (1-ad)·Cs·as + (1-as)·Cd·ad + as·ad·B(Cs, Cd) على ألوان غير مضروبة
        let cs = [s[0] / s[3], s[1] / s[3], s[2] / s[3]];
        let cd = [d[0] / da, d[1] / da, d[2] / da];
        let bm = blend_fn(blend, cs, cd);
        for i in 0..3 { d[i] = (1.0 - da) * sc[i] + (1.0 - sa) * d[i] + sa * da * bm[i].clamp(0.0, 1.0); }
        d[3] = sa + da * (1.0 - sa);
    }
}

/// دوال الدمج القياسية (نفس معادلات W3C Compositing الي يستخدمها أندرويد).
pub fn blend_fn(mode: u32, s: [f32; 3], d: [f32; 3]) -> [f32; 3] {
    fn hard(s: f32, d: f32) -> f32 { if s <= 0.5 { d * 2.0 * s } else { let t = 2.0 * s - 1.0; d + t - d * t } }
    fn soft(s: f32, d: f32) -> f32 {
        if s <= 0.5 { d - (1.0 - 2.0 * s) * d * (1.0 - d) } else {
            let dd = if d <= 0.25 { ((16.0 * d - 12.0) * d + 4.0) * d } else { d.sqrt() };
            d + (2.0 * s - 1.0) * (dd - d)
        }
    }
    let sep = |f: &dyn Fn(f32, f32) -> f32| [f(s[0], d[0]), f(s[1], d[1]), f(s[2], d[2])];
    match mode {
        1 => sep(&|s, d| s * d),
        2 => sep(&|s, d| s + d - s * d),
        4 => sep(&|s, d| hard(d, s)), // overlay = hard light مقلوب
        5 => sep(&|s, d| s.min(d)),
        6 => sep(&|s, d| s.max(d)),
        7 => sep(&|s, d| if d <= 0.0 { 0.0 } else if s >= 1.0 { 1.0 } else { (d / (1.0 - s)).min(1.0) }),
        8 => sep(&|s, d| if d >= 1.0 { 1.0 } else if s <= 0.0 { 0.0 } else { 1.0 - ((1.0 - d) / s).min(1.0) }),
        9 => sep(&|s, d| hard(s, d)),
        10 => sep(&|s, d| soft(s, d)),
        11 => sep(&|s, d| (s - d).abs()),
        12 => sep(&|s, d| s + d - 2.0 * s * d),
        13 => set_lum(set_sat(s, sat(d)), lum(d)),
        14 => set_lum(set_sat(d, sat(s)), lum(d)),
        15 => set_lum(s, lum(d)),
        16 => set_lum(d, lum(s)),
        _ => s,
    }
}
fn lum(c: [f32; 3]) -> f32 { 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] }
fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]); let x = c[0].max(c[1]).max(c[2]);
    let mut o = c;
    if n < 0.0 { for v in o.iter_mut() { *v = l + (*v - l) * l / (l - n).max(1e-6); } }
    if x > 1.0 { for v in o.iter_mut() { *v = l + (*v - l) * (1.0 - l) / (x - l).max(1e-6); } }
    o
}
fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] { let d = l - lum(c); clip_color([c[0] + d, c[1] + d, c[2] + d]) }
fn sat(c: [f32; 3]) -> f32 { c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]) }
fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mx = c[0].max(c[1]).max(c[2]); let mn = c[0].min(c[1]).min(c[2]);
    if mx - mn <= 1e-6 { return [0.0; 3]; }
    let mut o = [0.0; 3];
    for i in 0..3 { o[i] = (c[i] - mn) * s / (mx - mn); }
    o
}

fn argb(hi: f32, lo: f32, alpha: f32) -> [f32; 4] {
    let c = ((hi as u32) << 16) | (lo as u32 & 0xFFFF);
    let a = ((c >> 24) & 0xFF) as f32 / 255.0 * alpha;
    [((c >> 16) & 0xFF) as f32 / 255.0 * a, ((c >> 8) & 0xFF) as f32 / 255.0 * a, (c & 0xFF) as f32 / 255.0 * a, a]
}

/// يرسم قائمة رسم إلى صورة RGBA بحجم المشهد × `scale`. `assets`: صور مفكوكة حسب معرّف الأصل.
pub fn rasterize(doc: &Document, list: &[f32], assets: &HashMap<u64, Rgba>, scale: f32, background: bool) -> Rgba {
    let w = ((doc.width as f32 * scale).round().max(1.0)) as usize;
    let h = ((doc.height as f32 * scale).round().max(1.0)) as usize;
    let mut canvas = Buf::new(w, h);
    if background {
        let bg = argb((doc.background >> 16) as f32, (doc.background & 0xFFFF) as f32, 1.0);
        for p in canvas.c.iter_mut() {
            *p = bg;
        }
    }
    let mut layer: Option<(Buf, f32, u32)> = None;
    let mut fx: Vec<f32> = vec![];
    // قناع الطبقة الحالية: تغطية (0..1) لكل بكسل، ومعكوس أو لا
    let mut mask: Option<(Buf, bool)> = None;
    let n = list.first().copied().unwrap_or(0.0) as usize;
    let mut i = 1usize;
    let flush = |canvas: &mut Buf, layer: &mut Option<(Buf, f32, u32)>, mask: &mut Option<(Buf, bool)>, fx: &mut Vec<f32>| {
        if let Some((mut b, op, bl)) = layer.take() {
            if !fx.is_empty() { apply_fx(&mut b, fx, scale); }
            if let Some((m, inv)) = mask.take() {
                for (p, c) in b.c.iter_mut().zip(&m.c) {
                    let k = if inv { 1.0 - c[3].clamp(0.0, 1.0) } else { c[3].clamp(0.0, 1.0) };
                    for v in p.iter_mut() {
                        *v *= k;
                    }
                }
            }
            composite(canvas, &b, op, bl);
        }
        *mask = None;
        fx.clear();
    };
    let mut grad: Option<[f32; 7]> = None;
    let mut stops: Vec<(f32, [f32; 4])> = vec![];
    let mut tex: u8 = 0;
    let mut shade: Option<[f32; 6]> = None;
    for _ in 0..n {
        if i >= list.len() {
            break;
        }
        let kind = list[i];
        if kind == ITEM_LAYER {
            flush(&mut canvas, &mut layer, &mut mask, &mut fx);
            layer = Some((Buf::new(w, h), list[i + 2], list[i + 3] as u32));
            i += 4;
        } else if kind == crate::render::ITEM_TEX {
            tex = list[i + 1] as u8;
            i += 2;
        } else if kind == crate::render::ITEM_SHADE {
            shade = Some([list[i + 1] * scale, list[i + 2] * scale, list[i + 3] * scale, list[i + 4] * scale, list[i + 5], list[i + 6]]);
            i += 7;
        } else if kind == crate::render::ITEM_STOPS {
            let n = list[i + 1] as usize;
            stops = (0..n).map(|k| (list[i + 2 + k * 3], argb(list[i + 3 + k * 3], list[i + 4 + k * 3], 1.0))).collect();
            i += 2 + n * 3;
        } else if kind == crate::render::ITEM_GRAD {
            grad = Some([list[i + 1], list[i + 2], list[i + 3], list[i + 4] * scale, list[i + 5] * scale, list[i + 6] * scale, list[i + 7] * scale]);
            i += 8;
        } else if kind == ITEM_POLY {
            let col = argb(list[i + 3], list[i + 4], list[i + 5]);
            let cnt = list[i + 7] as usize;
            let pts: Vec<(f32, f32)> = (0..cnt).map(|k| (list[i + 8 + k * 2] * scale, list[i + 9 + k * 2] * scale)).collect();
            if let Some((b, _, _)) = layer.as_mut() {
                let sh = shade.take();
                let soft = sh.map_or(0.0, |s| s[0]);
                if let Some(g) = grad.take() {
                    let col2 = argb(g[1], g[2], list[i + 5]);
                    let mut m = Buf::new(b.w, b.h);
                    fill_poly(&mut m, &pts, [1.0, 1.0, 1.0, 1.0]);
                    blur_buf(&mut m, soft);
                    let (dx, dy) = (g[5] - g[3], g[6] - g[4]); let l2 = (dx * dx + dy * dy).max(1e-3);
                    for y in 0..b.h { for x in 0..b.w {
                        let cov = m.c[y * b.w + x][3]; if cov <= 0.0 { continue; }
                        let (px, py) = (x as f32 + 0.5 - g[3], y as f32 + 0.5 - g[4]);
                        if g[0] > 1.5 {
                            let u = (px * dx + py * dy) / l2; let v = (py * dx - px * dy) / l2;
                            let c = if crate::model::pattern_hit((g[0] - 1.0).round() as u8, u, v) { col2 } else { col };
                            let a = c[3] * cov; let d = &mut b.c[y * b.w + x];
                            for k in 0..3 { d[k] = c[k] * cov + d[k] * (1.0 - a); } d[3] = a + d[3] * (1.0 - a);
                            continue;
                        }
                        let t = if g[0] > 0.5 { ((px * px + py * py) / l2).sqrt() } else { (px * dx + py * dy) / l2 }.clamp(0.0, 1.0);
                        let c: [f32; 4] = if stops.is_empty() { std::array::from_fn(|k| col[k] + (col2[k] - col[k]) * t) } else {
                            // ألوان وسطية: نلگه القطعة الي بيها t (الشفافية من لون الشكل مضروبة)
                            let a0 = list[i + 5];
                            let mut seq: Vec<(f32, [f32; 4])> = vec![(0.0, col)];
                            seq.extend(stops.iter().map(|(p, c)| (*p, [c[0] * a0, c[1] * a0, c[2] * a0, c[3] * a0])));
                            seq.push((1.0, col2));
                            let j = seq.windows(2).position(|w| t <= w[1].0).unwrap_or(seq.len() - 2);
                            let (p0, c0) = seq[j]; let (p1, c1) = seq[j + 1];
                            let u = ((t - p0) / (p1 - p0).max(1e-6)).clamp(0.0, 1.0);
                            std::array::from_fn(|k| c0[k] + (c1[k] - c0[k]) * u)
                        };
                        let a = c[3] * cov; let d = &mut b.c[y * b.w + x];
                        for k in 0..3 { d[k] = c[k] * cov + d[k] * (1.0 - a); } d[3] = a + d[3] * (1.0 - a);
                    } }
                } else if tex > 0 {
                    // فرشاة بملمس: نرسم المضلع بقناع ونضرب كل بكسل بكثافة الحبيبات
                    let mut m = Buf::new(b.w, b.h);
                    fill_poly(&mut m, &pts, [1.0, 1.0, 1.0, 1.0]);
                    for y in 0..b.h { for x in 0..b.w {
                        let cov = m.c[y * b.w + x][3]; if cov <= 0.0 { continue; }
                        let g = crate::model::grain(tex, x as f32 / scale, y as f32 / scale);
                        let k = cov * g; if k <= 0.0 { continue; }
                        let d = &mut b.c[y * b.w + x];
                        for c in 0..4 { d[c] = col[c] * k + d[c] * (1.0 - col[3] * k); }
                    } }
                } else if soft >= 0.5 {
                    let mut m = Buf::new(b.w, b.h);
                    fill_poly(&mut m, &pts, [1.0, 1.0, 1.0, 1.0]);
                    blur_buf(&mut m, soft);
                    for (d, c) in b.c.iter_mut().zip(&m.c) { if c[3] > 0.0 { let k = 1.0 - col[3] * c[3]; for j in 0..4 { d[j] = col[j] * c[3] + d[j] * k; } } }
                } else {
                    fill_poly(b, &pts, col);
                }
                if let Some(s) = sh {
                    let sc = argb(s[4], s[5], list[i + 5]);
                    if sc[3] > 0.0 {
                        let mut m = Buf::new(b.w, b.h);
                        fill_poly(&mut m, &pts, [1.0, 1.0, 1.0, 1.0]);
                        let mut lit = Buf::new(b.w, b.h);
                        let moved: Vec<(f32, f32)> = pts.iter().map(|p| (p.0 + s[1], p.1 + s[2])).collect();
                        fill_poly(&mut lit, &moved, [1.0, 1.0, 1.0, 1.0]);
                        blur_buf(&mut lit, s[3]);
                        for (d, (c, l)) in b.c.iter_mut().zip(m.c.iter().zip(&lit.c)) {
                            let a = c[3] * (1.0 - l[3]).max(0.0); if a <= 0.0 { continue; }
                            let k = 1.0 - sc[3] * a; for j in 0..4 { d[j] = sc[j] * a + d[j] * k; }
                        }
                    }
                }
            }
            stops.clear();
            tex = 0;
            i += 8 + cnt * 2;
        } else if kind == crate::render::ITEM_FX {
            let n = list[i + 1] as usize;
            fx.extend_from_slice(&list[i + 2..i + 2 + n * 7]);
            i += 2 + n * 7;
        } else if kind == crate::render::ITEM_MASK {
            let inv = list[i + 2] > 0.5;
            let np = list[i + 3] as usize;
            let mut m = Buf::new(w, h);
            let mut k = i + 4;
            for _ in 0..np {
                let cnt = list[k] as usize;
                let pts: Vec<(f32, f32)> = (0..cnt).map(|j| (list[k + 1 + j * 2] * scale, list[k + 2 + j * 2] * scale)).collect();
                fill_poly(&mut m, &pts, [1.0, 1.0, 1.0, 1.0]);
                k += 1 + cnt * 2;
            }
            // قناع ثاني لنفس الطبقة = تقاطع ويا الأول
            mask = Some(match mask.take() {
                Some((prev, pinv)) => {
                    let mut out = Buf::new(w, h);
                    for (o, (a, b)) in out.c.iter_mut().zip(prev.c.iter().zip(m.c.iter())) {
                        let va = if pinv { 1.0 - a[3] } else { a[3] };
                        let vb = if inv { 1.0 - b[3] } else { b[3] };
                        *o = [1.0, 1.0, 1.0, va * vb];
                    }
                    (out, false)
                }
                None => (m, inv),
            });
            i = k;
        } else if kind == crate::render::ITEM_MESH {
            let asset = list[i + 2] as u64;
            let r = [list[i + 5], list[i + 6], list[i + 7], list[i + 8]];
            let (cols, rows) = (list[i + 9] as usize, list[i + 10] as usize);
            let n = (cols + 1) * (rows + 1);
            let v: Vec<(f32, f32)> = (0..n).map(|k| (list[i + 11 + k * 2] * scale, list[i + 12 + k * 2] * scale)).collect();
            if let (Some(img), Some((b, _, _))) = (assets.get(&asset), layer.as_mut()) {
                let uv = |c: usize, rw: usize| (r[2] * c as f32 / cols as f32, r[3] * rw as f32 / rows as f32);
                for rw in 0..rows { for c in 0..cols {
                    let (a0, a1, a2, a3) = (rw * (cols + 1) + c, rw * (cols + 1) + c + 1, (rw + 1) * (cols + 1) + c, (rw + 1) * (cols + 1) + c + 1);
                    draw_tri(b, img, r, [uv(c, rw), uv(c + 1, rw), uv(c, rw + 1)], [v[a0], v[a1], v[a2]]);
                    draw_tri(b, img, r, [uv(c + 1, rw), uv(c + 1, rw + 1), uv(c, rw + 1)], [v[a1], v[a3], v[a2]]);
                } }
            }
            i += 11 + n * 2;
        } else if kind == ITEM_IMAGE {
            let asset = list[i + 2] as u64;
            let r = [list[i + 5], list[i + 6], list[i + 7], list[i + 8]];
            let mut m = [0.0f32; 6];
            m.copy_from_slice(&list[i + 9..i + 15]);
            for v in m.iter_mut() {
                *v *= scale;
            }
            if let (Some(img), Some((b, _, _))) = (assets.get(&asset), layer.as_mut()) {
                draw_image(b, img, r, m);
            }
            i += 15;
        } else {
            break;
        }
    }
    flush(&mut canvas, &mut layer, &mut mask, &mut fx);
    let mut px = Vec::with_capacity(w * h * 4);
    for p in &canvas.c {
        let a = p[3].clamp(0.0, 1.0);
        let un = |v: f32| if a > 0.0 { ((v / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8 } else { 0 };
        px.extend_from_slice(&[un(p[0]), un(p[1]), un(p[2]), (a * 255.0 + 0.5) as u8]);
    }
    Rgba { w: w as u32, h: h as u32, px }
}

/// فك صور الأصول (PNG و JPG و WebP) من حاوية المشروع.
pub fn decode_assets(raw: &HashMap<u64, Vec<u8>>) -> HashMap<u64, Rgba> {
    let mut out = HashMap::new();
    for (id, bytes) in raw {
        if let Ok(img) = crate::import::raster::decode_any(bytes) {
            out.insert(*id, img);
        }
    }
    out
}

pub fn decode_png(bytes: &[u8]) -> Option<Rgba> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let data = &buf[..info.buffer_size()];
    let px = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some(Rgba { w, h, px })
}

pub fn encode_png(img: &Rgba) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, img.w, img.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().expect("png header");
        wr.write_image_data(&img.px).expect("png data");
    }
    out
}

#[cfg(test)]
mod multi_grad_tests {
    use crate::model::Gradient;
    #[test]
    fn gradient_with_many_colors_passes_through_middle() {
        let (c0, g) = Gradient::from_stops(false, 0.0, &[(0.0, 0xFFFF0000), (0.5, 0xFF00FF00), (1.0, 0xFF0000FF)]);
        assert_eq!(c0, 0xFFFF0000);
        assert_eq!(g.mid_n, 1);
        assert_eq!(g.sample(c0, 0.5), 0xFF00FF00);
        assert_eq!(g.sample(c0, 1.0), 0xFF0000FF);
        // بالرسم: مربع بتدرج أحمر→أخضر→أزرق، النص لازم يطلع أخضر
        let mut doc = crate::model::Document::new("t", 100, 20, 12, 1);
        doc.background = 0xFFFFFFFF;
        let mut list = vec![4.0, 2.0, 0.0, 1.0, 0.0];
        list.extend_from_slice(&[7.0, 1.0, 0.5, (0xFF00FF00u32 >> 16) as f32, (0xFF00FF00u32 & 0xFFFF) as f32]);
        list.extend_from_slice(&[5.0, 0.0, (0xFF0000FFu32 >> 16) as f32, (0xFF0000FFu32 & 0xFFFF) as f32, 0.0, 10.0, 100.0, 10.0]);
        list.extend_from_slice(&[0.0, 0.0, 1.0, (0xFFFF0000u32 >> 16) as f32, 0.0, 1.0, 0.0, 4.0, 0.0, 0.0, 100.0, 0.0, 100.0, 20.0, 0.0, 20.0]);
        let img = super::rasterize(&doc, &list, &Default::default(), 1.0, true);
        let px = |x: usize| { let o = (10 * img.w as usize + x) * 4; (img.px[o], img.px[o + 1], img.px[o + 2]) };
        let (r, gg, b) = px(50);
        assert!(gg > 200 && r < 40 && b < 40, "النص أخضر: {:?}", (r, gg, b));
        assert!(px(2).0 > 200 && px(97).2 > 200);
    }
}

#[cfg(test)]
mod grain_tests {
    use crate::model::{grain, Brush, GRAIN_TILE};
    #[test]
    fn texture_brushes_leave_paper_gaps_and_tile_seamlessly() {
        for kind in 1..=5u8 {
            let vals: Vec<f32> = (0..GRAIN_TILE * GRAIN_TILE).map(|i| grain(kind, (i % GRAIN_TILE) as f32, (i / GRAIN_TILE) as f32)).collect();
            let mean = vals.iter().sum::<f32>() / vals.len() as f32;
            let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / vals.len() as f32;
            assert!(var > 0.005, "ملمس {kind} لازم يتفاوت: {var}");
            assert!(mean > 0.15 && mean < 0.95, "ملمس {kind} متوسطه {mean}");
            // يتكرر بلا حدود
            assert_eq!(grain(kind, 3.0, 5.0), grain(kind, 3.0 + GRAIN_TILE as f32, 5.0 - GRAIN_TILE as f32));
        }
        assert_eq!(Brush::Pen.texture(), 0);
        // بالرسم: خط طباشير عريض يطلع بيه فراغات، والقلم العادي مصمت
        let mut doc = crate::model::Document::new("t", 200, 60, 12, 1);
        doc.background = 0xFFFFFFFF;
        let lid = doc.layers[0].id;
        for (k, br) in [(0usize, Brush::Pen), (1, Brush::Chalk)] {
            let mut d = doc.clone();
            d.layers.iter_mut().find(|l| l.id == lid).unwrap().cells.push(crate::model::Cell { frame: 0, strokes: vec![crate::model::Stroke {
                id: 50 + k as u64, color: 0xFF000000, width: 30.0, brush: br, opacity: 1.0,
                points: [(20.0, 30.0), (180.0, 30.0)].iter().map(|&(x, y)| crate::model::Pt { x, y, p: 1.0 }).collect(),
                fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }] });
            let img = super::rasterize(&d, &crate::render::draw_list(&d, 0.0, None), &Default::default(), 1.0, true);
            let light = (60..140).filter(|&x| img.px[((30 * 200 + x) * 4) as usize] > 128).count();
            if br == Brush::Pen { assert_eq!(light, 0, "القلم مصمت"); } else { assert!(light > 5, "الطباشير بيه فراغات: {light}"); }
        }
    }
}
