//! مخزن الأصوات: كل صوت يتولّد بالحساب داخل المحرك (بدون ملفات ولا حقوق لأحد)، والخطوات تنحط على لحظة لمس القدم للأرض.
use crate::model::*;
use serde::Serialize;
use std::f32::consts::PI;

pub const RATE: u32 = 22050;
const R: f32 = RATE as f32;

/// (المعرّف، الاسم، القسم)
pub const SOUNDS: &[(&str, &str, &str)] = &[
    ("step_wood", "خطوة خشب", "خطوات"), ("step_stone", "خطوة بلاط", "خطوات"), ("step_grass", "خطوة عشب", "خطوات"), ("step_snow", "خطوة ثلج", "خطوات"), ("step_metal", "خطوة حديد", "خطوات"), ("hoof", "حافر", "خطوات"),
    ("jump", "نطة", "كرتون"), ("boing", "نابض", "كرتون"), ("pop", "فرقعة", "كرتون"), ("whoosh", "هبّة سريعة", "كرتون"), ("slide_up", "صفارة صاعدة", "كرتون"), ("slide_down", "صفارة نازلة", "كرتون"), ("magic", "سحر", "كرتون"), ("blink", "رمشة", "كرتون"), ("fail", "فشل", "كرتون"), ("win", "فوز", "كرتون"),
    ("punch", "ضربة", "ضرب وصدمات"), ("land", "طيحة", "ضرب وصدمات"), ("crash", "تكسّر", "ضرب وصدمات"), ("explosion", "انفجار", "ضرب وصدمات"), ("slap", "صفعة", "ضرب وصدمات"),
    ("click", "نقرة", "أشياء"), ("knock", "دقة باب", "أشياء"), ("door", "باب يصرّ", "أشياء"), ("bell", "جرس", "أشياء"), ("phone", "تلفون", "أشياء"), ("clock", "ساعة", "أشياء"), ("coin", "فلوس", "أشياء"), ("typing", "كيبورد", "أشياء"), ("horn", "هورن سيارة", "أشياء"), ("engine", "محرك سيارة", "أشياء"),
    ("splash", "طشة ماي", "طبيعة"), ("drop", "قطرة", "طبيعة"), ("rain", "مطر", "طبيعة"), ("wind", "هوا", "طبيعة"), ("thunder", "رعد", "طبيعة"), ("fire", "نار", "طبيعة"), ("sea", "بحر", "طبيعة"), ("birds", "عصافير", "طبيعة"), ("night", "صراصير الليل", "طبيعة"),
    ("clap", "تصفيق", "ناس"), ("heartbeat", "دقات قلب", "ناس"), ("drumroll", "طبل تشويق", "ناس"),
];

struct Rng(u32);
impl Rng {
    fn n(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 >> 8) as f32 / 8388608.0 - 1.0 }
    fn u(&mut self) -> f32 { self.n() * 0.5 + 0.5 }
}
/// مرشح رنان: يرجع (منخفض، حزمة، عالي).
#[derive(Default)]
struct Svf { a: f32, b: f32 }
impl Svf {
    fn go(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        let g = (PI * (hz / R).min(0.45)).tan(); let k = 1.0 / q.max(0.3);
        let h = (x - self.b - (g + k) * self.a) / (1.0 + g * (g + k));
        let bp = g * h + self.a; self.a = g * h + bp; let lp = g * bp + self.b; self.b = g * bp + lp; (lp, bp, h)
    }
}
type Buf = Vec<f32>;
fn buf(s: f32) -> Buf { vec![0.0; (s * R) as usize] }
/// ضجيج مرشّح: تردد وغلاف بالوقت.
fn hiss(o: &mut Buf, r: &mut Rng, at: f32, len: f32, amp: f32, q: f32, kind: u8, hz: impl Fn(f32) -> f32, env: impl Fn(f32) -> f32) {
    let mut f = Svf::default(); let s = (at * R) as usize;
    for i in 0..(len * R) as usize { let Some(x) = o.get_mut(s + i) else { break }; let t = i as f32 / R; let v = f.go(r.n(), hz(t), q); *x += [v.0, v.1, v.2][kind as usize] * amp * env(t); }
}
fn tone(o: &mut Buf, at: f32, len: f32, amp: f32, hz: impl Fn(f32) -> f32, wave: impl Fn(f32) -> f32, env: impl Fn(f32) -> f32) {
    let s = (at * R) as usize; let mut p = 0.0f32;
    for i in 0..(len * R) as usize { let Some(x) = o.get_mut(s + i) else { break }; let t = i as f32 / R; p = (p + hz(t) / R).fract(); *x += wave(p) * amp * env(t); }
}
fn sin(p: f32) -> f32 { (p * 2.0 * PI).sin() }
fn tri(p: f32) -> f32 { 4.0 * (p - 0.5).abs() - 1.0 }
fn saw(p: f32) -> f32 { 2.0 * p - 1.0 }
fn sq(p: f32) -> f32 { if p < 0.5 { 0.7 } else { -0.7 } }
fn dec(k: f32) -> impl Fn(f32) -> f32 { move |t| (-t * k).exp() * (t * 700.0).min(1.0) }
fn bump(len: f32) -> impl Fn(f32) -> f32 { move |t| (PI * (t / len).clamp(0.0, 1.0)).sin() }
/// بداية ونهاية ناعمة للأصوات الطويلة (تنعاد بدون طقة).
fn bed(len: f32) -> impl Fn(f32) -> f32 { move |t| (t / 0.25).min((len - t) / 0.25).clamp(0.0, 1.0) }

fn step(o: &mut Buf, r: &mut Rng, at: f32, kind: &str, g: f32) {
    let v = 1.0 + 0.12 * r.n();
    match kind {
        "step_stone" => { hiss(o, r, at, 0.05, 1.0 * g, 2.0, 1, |_| 2400.0 * v, dec(90.0)); tone(o, at, 0.09, 0.45 * g, |t| 190.0 * v * (1.0 - t * 3.0), sin, dec(45.0)); hiss(o, r, at + 0.07, 0.05, 0.3 * g, 1.5, 1, |_| 3000.0 * v, dec(70.0)); }
        "step_grass" => { for k in 0..5 { let d = 0.018 * k as f32 + 0.01 * r.u(); hiss(o, r, at + d, 0.09, 0.42 * g, 0.8, 2, |_| 2600.0 * v, dec(38.0)); } hiss(o, r, at, 0.1, 0.5 * g, 0.7, 0, |_| 240.0, dec(30.0)); }
        "step_snow" => { for k in 0..14 { let d = 0.011 * k as f32; let a = (0.3 + 0.7 * r.u()) * 0.5 * g; hiss(o, r, at + d, 0.03, a, 1.4, 1, |_| 1500.0 * v + 900.0 * k as f32 / 14.0, dec(110.0)); } }
        "step_metal" => { for (h, a) in [(410.0, 0.35), (987.0, 0.25), (1730.0, 0.16), (2660.0, 0.1)] { tone(o, at, 0.4, a * g, |_| h * v, sin, dec(13.0)); } hiss(o, r, at, 0.03, 0.8 * g, 1.0, 1, |_| 3200.0, dec(140.0)); }
        "hoof" => { tone(o, at, 0.09, 0.8 * g, |t| 820.0 * v * (1.0 - t * 4.0).max(0.4), sin, dec(60.0)); tone(o, at, 0.12, 0.5 * g, |_| 330.0 * v, tri, dec(48.0)); hiss(o, r, at, 0.03, 0.5 * g, 1.2, 1, |_| 1900.0, dec(130.0)); }
        _ => { tone(o, at, 0.16, 0.8 * g, |t| 120.0 * v * (1.0 - t * 2.0).max(0.5), sin, dec(32.0)); tone(o, at, 0.08, 0.3 * g, |_| 310.0 * v, tri, dec(50.0)); hiss(o, r, at, 0.04, 0.7 * g, 1.2, 1, |_| 1100.0 * v, dec(85.0)); }
    }
}

/// صوت كامل بمدى -1..1، متساوي العلو.
pub fn sound(id: &str, seed: u32) -> Option<Buf> {
    let r = &mut Rng(seed.wrapping_mul(0x9E3779B9) | 1);
    let mut o;
    match id {
        s if s.starts_with("step_") || s == "hoof" => { SOUNDS.iter().find(|x| x.0 == s)?; o = buf(0.42); step(&mut o, r, 0.0, s, 1.0); }
        "jump" => { o = buf(0.32); tone(&mut o, 0.0, 0.3, 0.8, |t| 240.0 + 1900.0 * t * t * 3.0 + 500.0 * t, tri, bump(0.3)); }
        "boing" => { o = buf(1.0); tone(&mut o, 0.0, 1.0, 0.8, |t| 150.0 + 60.0 * (t * 2.0 * PI * (26.0 - 14.0 * t)).sin() * (1.0 - t), |p| sin(p) + 0.4 * sin(2.0 * p) + 0.25 * sin(3.0 * p), dec(4.0)); }
        "pop" => { o = buf(0.14); tone(&mut o, 0.0, 0.12, 1.0, |t| 420.0 + 9000.0 * t, sin, dec(38.0)); hiss(&mut o, r, 0.0, 0.01, 0.5, 1.0, 1, |_| 2500.0, dec(300.0)); }
        "whoosh" => { o = buf(0.5); hiss(&mut o, r, 0.0, 0.5, 2.0, 1.6, 1, |t| 350.0 + 2400.0 * (PI * t / 0.5).sin().powi(2), |t| bump(0.5)(t).powi(2)); }
        "slide_up" => { o = buf(0.8); tone(&mut o, 0.0, 0.8, 0.8, |t| 420.0 * (t * 2.1f32).exp2() + 9.0 * (t * 38.0).sin(), sin, bed(0.8)); }
        "slide_down" => { o = buf(0.9); tone(&mut o, 0.0, 0.9, 0.8, |t| 1700.0 * (-t * 2.4f32).exp2() + 9.0 * (t * 38.0).sin(), sin, bed(0.9)); }
        "magic" => { o = buf(1.6); for k in 0..22 { let h = [523.25, 659.26, 783.99, 987.77, 1174.7][k % 5] * [1.0, 2.0, 4.0][k / 8 % 3]; tone(&mut o, k as f32 * 0.045 + r.u() * 0.02, 0.7, 0.22, |_| h, |p| sin(p) + 0.3 * sin(3.0 * p), dec(7.0)); } }
        "blink" => { o = buf(0.12); tone(&mut o, 0.0, 0.05, 0.7, |_| 1850.0, sin, dec(70.0)); tone(&mut o, 0.05, 0.06, 0.8, |_| 2500.0, sin, dec(60.0)); }
        "fail" => { o = buf(1.7); for (k, h) in [311.1, 293.7, 277.2, 261.6].iter().enumerate() { let l = if k == 3 { 0.75 } else { 0.28 }; tone(&mut o, k as f32 * 0.31, l, 0.5, |t| h * (1.0 + if k == 3 { 0.02 * (t * 34.0).sin() } else { 0.0 }), |p| 0.6 * saw(p) + 0.4 * sin(p), bump(l)); } let mut f = Svf::default(); for x in o.iter_mut() { *x = f.go(*x, 1100.0, 0.8).0; } }
        "win" => { o = buf(1.5); for (k, h) in [523.25, 659.26, 783.99, 1046.5].iter().enumerate() { let l = if k == 3 { 0.9 } else { 0.18 }; for d in [1.0, 1.004] { tone(&mut o, k as f32 * 0.13, l, 0.3, |_| h * d, |p| sq(p) * 0.5 + tri(p), dec(if k == 3 { 3.0 } else { 7.0 })); } } }
        "punch" => { o = buf(0.3); tone(&mut o, 0.0, 0.25, 1.0, |t| 160.0 * (-t * 9.0).exp() + 45.0, sin, dec(16.0)); hiss(&mut o, r, 0.0, 0.07, 1.4, 0.8, 1, |_| 900.0, dec(50.0)); }
        "land" => { o = buf(0.55); tone(&mut o, 0.0, 0.5, 1.0, |t| 95.0 * (-t * 5.0).exp() + 38.0, sin, dec(9.0)); hiss(&mut o, r, 0.0, 0.3, 0.9, 0.7, 0, |_| 420.0, dec(16.0)); }
        "slap" => { o = buf(0.2); hiss(&mut o, r, 0.0, 0.12, 1.6, 0.9, 1, |_| 1700.0, dec(42.0)); hiss(&mut o, r, 0.012, 0.1, 0.8, 0.8, 2, |_| 2500.0, dec(60.0)); }
        "crash" => { o = buf(1.5); hiss(&mut o, r, 0.0, 0.25, 1.2, 0.6, 2, |_| 1400.0, dec(18.0)); for _ in 0..46 { let (a, h, g) = (r.u().powi(2) * 0.9, 1500.0 + 5200.0 * r.u(), 0.28 * r.u()); tone(&mut o, a, 0.3, g, |_| h, sin, dec(18.0 + 20.0 * a)); } }
        "explosion" => { o = buf(2.4); hiss(&mut o, r, 0.0, 2.4, 2.6, 0.7, 0, |t| 1300.0 * (-t * 2.6).exp() + 70.0, dec(1.9)); tone(&mut o, 0.0, 1.2, 0.9, |t| 70.0 * (-t * 1.5).exp() + 26.0, sin, dec(3.0)); for x in o.iter_mut() { *x = (*x * 1.6).tanh(); } }
        "click" => { o = buf(0.05); tone(&mut o, 0.0, 0.03, 0.9, |_| 2100.0, sin, dec(170.0)); hiss(&mut o, r, 0.0, 0.01, 0.6, 1.0, 2, |_| 3000.0, dec(400.0)); }
        "knock" => { o = buf(0.95); for k in 0..3 { let a = k as f32 * 0.24; tone(&mut o, a, 0.12, 0.9, |_| 190.0, sin, dec(38.0)); tone(&mut o, a, 0.07, 0.5, |_| 470.0, tri, dec(60.0)); hiss(&mut o, r, a, 0.02, 0.6, 1.0, 1, |_| 1600.0, dec(180.0)); } }
        "door" => { o = buf(1.7); let mut f = Svf::default(); let mut p = 0.0f32; for i in 0..(1.5 * R) as usize { let t = i as f32 / R; p += (38.0 + 34.0 * (t * 2.3).sin() + 9.0 * r.n()) / R; let x = if p >= 1.0 { p -= 1.0; 6.0 } else { 0.0 }; let v = f.go(x, 900.0 + 500.0 * (t * 1.7).sin(), 9.0).1; o[i] += v * bump(1.5)(t); } step(&mut o, r, 1.48, "step_wood", 0.9); }
        "bell" => { o = buf(2.4); for (m, a, k) in [(1.0, 0.5, 1.6), (2.0, 0.35, 2.2), (2.76, 0.3, 3.0), (5.4, 0.16, 5.0), (8.9, 0.08, 9.0)] { tone(&mut o, 0.0, 2.4, a, |_| 660.0 * m, sin, dec(k)); } }
        "phone" => { o = buf(2.0); for k in 0..2 { tone(&mut o, k as f32 * 0.62, 0.45, 0.5, |_| 440.0, |p| sin(p), |t| (0.55 + 0.45 * (t * 2.0 * PI * 20.0).sin()) * bed(0.45)(t).powf(0.3)); tone(&mut o, k as f32 * 0.62, 0.45, 0.4, |_| 480.0, |p| sin(p) + 0.5 * sin(4.0 * p), |t| (0.55 + 0.45 * (t * 2.0 * PI * 20.0).sin()) * bed(0.45)(t).powf(0.3)); } }
        "clock" => { o = buf(4.0); for k in 0..4 { let h = if k % 2 == 0 { 2300.0 } else { 1800.0 }; tone(&mut o, k as f32, 0.04, 0.8, |_| h, sin, dec(150.0)); hiss(&mut o, r, k as f32, 0.02, 0.6, 2.0, 1, |_| 3500.0, dec(220.0)); } }
        "coin" => { o = buf(0.7); tone(&mut o, 0.0, 0.08, 0.6, |_| 987.77, sq, |_| 0.8); tone(&mut o, 0.08, 0.6, 0.6, |_| 1318.5, sq, dec(6.0)); }
        "typing" => { o = buf(1.8); let mut a = 0.0; while a < 1.7 { let h = 1600.0 + 900.0 * r.u(); let g = 0.5 + 0.4 * r.u(); hiss(&mut o, r, a, 0.03, g, 1.6, 1, |_| h, dec(130.0)); tone(&mut o, a, 0.03, 0.25, |_| 260.0, tri, dec(120.0)); a += 0.07 + 0.11 * r.u(); } }
        "horn" => { o = buf(0.9); for h in [349.2, 440.0] { tone(&mut o, 0.0, 0.8, 0.35, |_| h, |p| saw(p) * 0.6 + sq(p) * 0.5, |t| bed(0.8)(t).powf(0.15)); } let mut f = Svf::default(); for x in o.iter_mut() { *x = f.go(*x, 2600.0, 0.7).0; } }
        "engine" => { o = buf(4.0); let mut f = Svf::default(); tone(&mut o, 0.0, 4.0, 0.6, |t| 42.0 + 1.5 * (t * 2.0 * PI * 1.0).sin(), |p| saw(p) + 0.6 * saw((2.0 * p).fract()), |_| 1.0); hiss(&mut o, r, 0.0, 4.0, 0.25, 0.6, 0, |_| 300.0, |_| 1.0); let e = bed(4.0); for (i, x) in o.iter_mut().enumerate() { *x = f.go(*x, 480.0, 0.8).0 * e(i as f32 / R); } }
        "splash" => { o = buf(1.1); hiss(&mut o, r, 0.0, 0.9, 1.6, 0.7, 1, |t| 1700.0 - 900.0 * t, dec(6.0)); for _ in 0..16 { let (a, h) = (0.1 + 0.7 * r.u(), 500.0 + 900.0 * r.u()); tone(&mut o, a, 0.08, 0.18, |t| h + 5000.0 * t, sin, dec(40.0)); } }
        "drop" => { o = buf(0.25); tone(&mut o, 0.0, 0.2, 1.0, |t| 700.0 + 6500.0 * t * t * 6.0, sin, dec(22.0)); }
        "rain" => { o = buf(5.0); hiss(&mut o, r, 0.0, 5.0, 0.5, 0.5, 2, |_| 1800.0, |_| 1.0); for _ in 0..420 { let (a, h, g) = (r.u() * 4.9, 2000.0 + 4500.0 * r.u(), 0.35 * r.u()); hiss(&mut o, r, a, 0.02, g, 2.5, 1, |_| h, dec(200.0)); } let e = bed(5.0); for (i, x) in o.iter_mut().enumerate() { *x *= e(i as f32 / R); } }
        "wind" => { o = buf(6.0); hiss(&mut o, r, 0.0, 6.0, 1.6, 2.6, 1, |t| 420.0 + 230.0 * (t * 1.05).sin() + 120.0 * (t * 2.6).sin(), |t| bed(6.0)(t) * (0.55 + 0.45 * (t * 1.05).sin())); }
        "thunder" => { o = buf(3.6); hiss(&mut o, r, 0.0, 0.25, 1.4, 0.6, 1, |_| 1500.0, dec(14.0)); hiss(&mut o, r, 0.08, 3.5, 3.0, 0.7, 0, |t| 260.0 * (-t).exp() + 60.0, |t| (1.0 - (-t * 9.0).exp()) * (-t * 1.1).exp() * (0.6 + 0.4 * (t * 11.0).sin() * (t * 4.3).cos())); }
        "fire" => { o = buf(5.0); hiss(&mut o, r, 0.0, 5.0, 0.55, 0.6, 0, |t| 420.0 + 120.0 * (t * 7.0).sin(), |_| 1.0); for _ in 0..70 { let (a, h, g) = (r.u() * 4.9, 1200.0 + 3500.0 * r.u(), 0.3 + 0.8 * r.u()); hiss(&mut o, r, a, 0.02, g, 1.2, 1, |_| h, dec(220.0)); } let e = bed(5.0); for (i, x) in o.iter_mut().enumerate() { *x *= e(i as f32 / R); } }
        "sea" => { o = buf(8.0); hiss(&mut o, r, 0.0, 8.0, 1.0, 0.5, 0, |t| 500.0 + 1500.0 * (0.5 - 0.5 * (t * 2.0 * PI / 4.0).cos()), |t| bed(8.0)(t) * (0.25 + 0.75 * (0.5 - 0.5 * (t * 2.0 * PI / 4.0).cos()).powi(2))); }
        "birds" => { o = buf(4.0); for _ in 0..9 { let (a, h) = (r.u() * 3.4, 2600.0 + 1700.0 * r.u()); let n = 2 + (r.u() * 4.0) as usize; let up = r.n(); for k in 0..n { tone(&mut o, a + k as f32 * 0.09, 0.07, 0.35, |t| h + up * 9000.0 * t + 260.0 * (t * 190.0).sin(), sin, bump(0.07)); } } }
        "night" => { o = buf(4.0); for k in 0..5 { let a = 0.1 + k as f32 * 0.78; for j in 0..9 { tone(&mut o, a + j as f32 * 0.042, 0.03, 0.4, |_| 4300.0, sin, bump(0.03)); } } hiss(&mut o, r, 0.0, 4.0, 0.03, 0.6, 0, |_| 900.0, bed(4.0)); }
        "clap" => { o = buf(2.6); for _ in 0..170 { let (a, h, g) = (r.u() * 2.3, 900.0 + 1300.0 * r.u(), 0.25 + 0.4 * r.u()); hiss(&mut o, r, a, 0.05, g, 1.3, 1, |_| h, dec(75.0)); } let e = bed(2.6); for (i, x) in o.iter_mut().enumerate() { *x *= e(i as f32 / R); } }
        "heartbeat" => { o = buf(3.2); for k in 0..4 { for (d, g) in [(0.0, 1.0), (0.24, 0.7)] { tone(&mut o, k as f32 * 0.8 + d, 0.2, g, |t| 62.0 - 90.0 * t, |p| sin(p) + 0.35 * sin(2.0 * p), dec(18.0)); } } }
        "drumroll" => { o = buf(3.0); let mut a = 0.0; while a < 2.55 { let g = 0.3 + 0.5 * a / 2.6; hiss(&mut o, r, a, 0.07, g, 0.8, 1, |_| 1500.0, dec(48.0)); tone(&mut o, a, 0.07, 0.4 * g, |_| 185.0, sin, dec(40.0)); a += 0.052; } hiss(&mut o, r, 2.6, 0.4, 1.6, 0.6, 2, |_| 2400.0, dec(8.0)); tone(&mut o, 2.6, 0.3, 1.0, |_| 90.0, sin, dec(14.0)); }
        _ => return None,
    }
    level(&mut o);
    Some(o)
}

fn level(o: &mut Buf) {
    let peak = o.iter().fold(0.0f32, |a, x| a.max(x.abs())).max(1e-6);
    let n = o.len();
    // آخر 5 ملي ثانية تنزل للصفر: بدون طقة
    let tail = (R * 0.005) as usize;
    for (i, x) in o.iter_mut().enumerate() { *x *= 0.89 / peak * ((n - i) as f32 / tail as f32).min(1.0); }
}

pub fn wav(o: &[f32]) -> Vec<u8> {
    let n = o.len() as u32 * 2;
    let mut v = Vec::with_capacity(44 + n as usize);
    v.extend(b"RIFF"); v.extend((36 + n).to_le_bytes()); v.extend(b"WAVEfmt "); v.extend(16u32.to_le_bytes()); v.extend(1u16.to_le_bytes()); v.extend(1u16.to_le_bytes());
    v.extend(RATE.to_le_bytes()); v.extend((RATE * 2).to_le_bytes()); v.extend(2u16.to_le_bytes()); v.extend(16u16.to_le_bytes()); v.extend(b"data"); v.extend(n.to_le_bytes());
    for x in o { v.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); }
    v
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Touch { pub frame: f32, /** قوة النزول 0..1 */ pub force: f32, pub foot: usize }

/// لحظات لمس كل قدم للأرض: ارتفعت عن أرضها ورجعت لمستها.
pub fn touches(doc: &Document, from: f32, to: f32) -> Vec<Touch> {
    let legs = crate::gait::limbs_of(doc);
    let mut out = vec![];
    if legs.is_empty() || to <= from { return out; }
    let sub = 2; // نص إطار: اللحظة بدقة ١/٤٨ ثانية
    let n = ((to - from) * sub as f32) as usize;
    let ys: Vec<Vec<f32>> = (0..=n).map(|i| { let w = crate::render::frame_ctx(doc, from + i as f32 / sub as f32).world; legs.iter().map(|l| w[*l.chain.last().unwrap()].apply(l.tip.0, l.tip.1).1).collect() }).collect();
    let fps = doc.fps.max(1) as f32;
    for (k, l) in legs.iter().enumerate() {
        let y = |i: usize| ys[i][k];
        let (up, near) = (l.len * 0.05, l.len * 0.018);
        let win = (fps * 0.7) as usize * sub;
        let mut high = 0.0f32; let mut air = false; let mut last = -1e9;
        for i in 0..=n {
            // أرض هاي القدم بهالوقت: أوطى مكان وصلته قريب من هسه
            let floor = (i.saturating_sub(win)..=(i + win).min(n)).map(y).fold(f32::MIN, f32::max);
            let h = floor - y(i);
            if h > up { air = true; high = high.max(h); }
            else if air && h <= near {
                let f = from + i as f32 / sub as f32;
                if f - last > fps * 0.12 { out.push(Touch { frame: f, force: (0.45 + high / l.len * 1.6).min(1.0), foot: k }); last = f; }
                air = false; high = 0.0;
            }
        }
    }
    out.sort_by(|a, b| a.frame.total_cmp(&b.frame));
    out
}

/// مقطع واحد بيه كل الخطوات بوقتها.
pub fn steps(t: &[Touch], fps: f32, from: f32, surface: &str) -> Option<Buf> {
    SOUNDS.iter().find(|x| x.0 == surface)?;
    let end = t.last()?.frame - from;
    let mut o = buf(end / fps + 0.5);
    let mut r = Rng(0x51F15EED);
    for x in t { step(&mut o, &mut r, (x.frame - from) / fps, surface, x.force); }
    level(&mut o);
    Some(o)
}
