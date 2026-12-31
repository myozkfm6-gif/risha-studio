//! التمثيل: حركات مبنية على نفس محلل الجسم مال الكاميرا (قدم ثابتة على الأرض، وركب تنثني صح):
//! رقص على الإيقاع، نقل حركة من شخصية لشخصية، ومشاهد بين شخصيتين (مصافحة، حضن، دفع، كف بكف).
use crate::anim::{evaluate_keys, Local};
use crate::geom::{wrap_angle, Affine};
use crate::model::*;
use crate::perform::{lay, two_bone, Live, Move, Puppet};
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

fn smooth(u: f32) -> f32 { let u = u.clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) }
fn puppet(doc: &Document, who: Option<&str>, frame: f32) -> Result<Puppet, String> {
    let p = crate::cast::with(doc, who, |d| Puppet::build(d, frame, true))?;
    if p.root.is_none() { return Err("الشخصية ما بيها عظام: ابنِ الهيكل أولاً".into()); }
    Ok(p)
}

// ---------------------------------------------------------------- الإيقاع
#[derive(Clone, Debug, Serialize)]
pub struct Beats { pub bpm: f32, pub times: Vec<f32> }

/// يلگي ضربات الأغنية: طاقة الصوت كل 10 ملي، البدايات القوية، السرعة بالارتباط الذاتي، وبعدها كل ضربة تنسحب لأقرب بداية.
pub fn beats(pcm: &[f32], rate: u32) -> Option<Beats> {
    let hop = (rate as usize / 100).max(1);
    let n = pcm.len() / hop;
    if n < 300 { return None; }
    // طاقة الجهير والكل: الطبل بالجهير
    let k = 1.0 - (-2.0 * PI * 150.0 / rate as f32).exp();
    let (mut low, mut env) = (0.0f32, Vec::with_capacity(n));
    for w in pcm.chunks_exact(hop) {
        let (mut a, mut b) = (0.0, 0.0);
        for x in w { low += (x - low) * k; a += low * low; b += x * x; }
        env.push(((a * 4.0 + b * 0.5) / hop as f32 + 1e-8).ln());
    }
    let mut on: Vec<f32> = (0..n).map(|i| if i < 2 { 0.0 } else { (env[i] - env[i - 2]).max(0.0) }).collect();
    // نطرح المعدل المحلي حتى المقطع العالي ما يغطي الباقي
    let avg: Vec<f32> = (0..n).map(|i| { let (a, b) = (i.saturating_sub(40), (i + 40).min(n)); on[a..b].iter().sum::<f32>() / (b - a) as f32 }).collect();
    for i in 0..n { on[i] = (on[i] - avg[i]).max(0.0); }
    if on.iter().sum::<f32>() < 1.0 { return None; }
    let m = n.min(9000);
    let ac = |lag: usize| (lag..m).map(|i| on[i] * (on[i - lag] + 0.5 * on[i - lag + 1] + 0.5 * on[(i - lag).saturating_sub(1)])).sum::<f32>() / (m - lag) as f32;
    // 60 إلى 180 ضربة، والمفضل حوالي 120
    let (mut best, mut lag) = (0.0, 50);
    for l in 33..=100 { let p = (-(((l as f32 / 50.0).log2()) / 0.9).powi(2) * 0.5).exp(); let v = (ac(l) + 0.5 * ac((l * 2).min(m / 2))) * p; if v > best { best = v; lag = l; } }
    // دقة أعلى من 10 ملي: نقيس على 8 ضربات
    let mut period = lag as f32;
    let (mut b8, mut l8) = (0.0, lag * 8);
    if m > lag * 20 { for l in lag * 8 - 6..=lag * 8 + 6 { let v = ac(l); if v > b8 { b8 = v; l8 = l; } } period = l8 as f32 / 8.0; }
    // الطور: البداية الي تجمع أكثر ضربات
    let at = |x: f32| { let i = x.round() as usize; if i < n { on[i] + 0.6 * on[i.saturating_sub(1)] + 0.6 * on[(i + 1).min(n - 1)] } else { 0.0 } };
    let (mut ph, mut pv) = (0.0, -1.0);
    for i in 0..lag { let mut s = 0.0; let mut x = i as f32; while x < m as f32 { s += at(x); x += period; } if s > pv { pv = s; ph = i as f32; } }
    let mut times = vec![]; let mut x = ph;
    while x < n as f32 {
        let (mut bi, mut bv) = (x, at(x) * 1.05);
        for d in -5..=5 { let q = x + d as f32; if q >= 0.0 { let v = at(q) * (1.0 - 0.06 * (d as f32).abs()); if v > bv { bv = v; bi = q; } } }
        if bv > 0.4 { x += (bi - x) * 0.4; }
        times.push(x / 100.0);
        x += period;
    }
    Some(Beats { bpm: 6000.0 / period, times })
}

// ---------------------------------------------------------------- الرقص
pub const DANCES: &[(&str, &str)] = &[("groove", "رقص خفيف"), ("hype", "حماس وإيدين فوگ"), ("disco", "ديسكو"), ("side", "خطوة يمين ويسار"), ("dabke", "دبكة"), ("robot", "روبوت")];

/// حركة الرقص بلحظة: `b` رقم الضربة ويا الكسر.
fn dance_at(style: &str, b: f32, k: f32) -> Move {
    let bar = b.rem_euclid(8.0);
    let (i, u) = (b.floor() as i64, b.fract());
    let side = if i.rem_euclid(2) == 0 { -1.0 } else { 1.0 };
    // ينزل على الضربة ويصعد بيناتها
    let dip = (1.0 - (PI * u).sin()).powi(2);
    let sway = -side * (PI * u).cos();
    let lift = |on: bool, h: f32| if on { -(PI * u).sin().powi(2) * h } else { 0.0 };
    let mut m = Move::default();
    let down = (100f32.to_radians(), 95f32.to_radians());
    let arm = |s: usize, a: f32, f: f32| if s == 0 { Some((PI - a.to_radians(), PI - f.to_radians())) } else { Some((a.to_radians(), f.to_radians())) };
    let _ = down;
    match style {
        "hype" => {
            m.hip = (0.05 * sway * k, 0.13 * dip * k); m.lean = 0.04 * sway * k; m.head = 0.12 * sway * k;
            let p = 20.0 * dip * k;
            m.arms = [arm(0, -50.0 + p, -85.0 + p * 0.5), arm(1, -50.0 + p, -85.0 + p * 0.5)];
            m.foot = [(0.0, lift(side < 0.0, 0.1 * k)), (0.0, lift(side > 0.0, 0.1 * k))];
        }
        "disco" => {
            // إيد تأشر فوگ برا وإيد عالخصر، تتبدل كل ضربتين
            let on = if (i.div_euclid(2)).rem_euclid(2) == 0 { 1 } else { 0 };
            let t = if i.rem_euclid(2) == 0 { smooth(u * 3.0) } else { 1.0 };
            let up = |s: usize| { let g = if s == on { t } else { 1.0 - t }; arm(s, 65.0 - 115.0 * g, 130.0 - 185.0 * g) };
            m.arms = [up(0), up(1)];
            let d = if on == 1 { 1.0 } else { -1.0 } * (2.0 * t - 1.0);
            m.hip = (0.1 * d * k, 0.07 * dip * k); m.lean = -0.1 * d * k; m.head = 0.1 * d * k;
        }
        "side" => {
            // خطوة، ضم، خطوة، ضم
            let c = b.rem_euclid(4.0); let w = 0.45 * k;
            let e = |a: f32| smooth((c - a) / 0.6);
            let (l, r) = (w * (e(1.0) - e(2.0)), w * (e(0.0) - e(3.0)));
            let h = |a: f32| { let q = ((c - a) / 0.6).clamp(0.0, 1.0); -(PI * q).sin() * 0.08 };
            m.foot = [(l, h(1.0) + h(2.0)), (r, h(0.0) + h(3.0))];
            m.hip = ((l + r) * 0.5, 0.06 * dip * k); m.lean = 0.05 * sway * k; m.head = 0.08 * sway * k;
            let a = 15.0 * sway * k;
            m.arms = [arm(0, 60.0 + a, 20.0 + a), arm(1, 60.0 - a, 20.0 - a)];
        }
        "dabke" => {
            // ست عدّات: خطوتين، رفسة، نزلة، ضربتين بالأرض
            let c = b.rem_euclid(6.0); let q = c.fract(); let s = c.floor() as i32; let up = (PI * q).sin();
            m.hip = (0.04 * sway * k, (0.05 + 0.09 * dip) * k);
            match s {
                0 => m.foot[0] = (-0.10 * up * k, -0.14 * up * k),
                1 => m.foot[1] = (0.10 * up * k, -0.14 * up * k),
                2 => { m.foot[0] = (-0.42 * up * k, -0.30 * up * k); m.lean = 0.12 * up * k; }
                3 => m.foot[1] = (0.0, -0.10 * up * k),
                _ => { m.foot[1] = (0.12 * k * up, -0.22 * up * k); m.hip.1 += 0.06 * (1.0 - up) * k; }
            }
            m.head = 0.05 * sway * k;
            m.arms = [arm(0, 72.0, 80.0 - 14.0 * dip * k), arm(1, 72.0, 80.0 - 14.0 * dip * k)];
        }
        "robot" => {
            // وضعيات ثابتة تتبدل بسرعة على الضربة
            const P: [[(f32, f32); 2]; 4] = [[(0.0, -90.0), (80.0, 90.0)], [(0.0, 90.0), (0.0, 0.0)], [(80.0, 0.0), (0.0, -90.0)], [(20.0, 100.0), (20.0, 100.0)]];
            let t = smooth(u * 5.0); let (a, c) = (P[(i - 1).rem_euclid(4) as usize], P[i.rem_euclid(4) as usize]);
            let g = |s: usize| arm(s, a[s].0 + (c[s].0 - a[s].0) * t, a[s].1 + (c[s].1 - a[s].1) * t);
            m.arms = [g(0), g(1)];
            let d = side * (2.0 * t - 1.0);
            m.hip = (0.05 * d * k, 0.04 * k); m.lean = 0.09 * d * k; m.head = -0.1 * d * k;
        }
        _ => {
            m.hip = (0.09 * sway * k, 0.10 * dip * k); m.lean = -0.06 * sway * k; m.head = 0.09 * sway * k;
            m.foot = [(0.0, lift(side < 0.0, 0.05 * k)), (0.0, lift(side > 0.0, 0.05 * k))];
            let a = 22.0 * sway * k;
            m.arms = [arm(0, 70.0 + a, -5.0 + a * 1.5), arm(1, 70.0 - a, -5.0 - a * 1.5)];
            // آخر ضربتين بكل ثمانية: الإيدين فوگ
            if bar >= 6.0 { let g = smooth((bar - 6.0) * 2.0) * smooth((8.0 - bar) * 2.0); for s in 0..2 { if let Some((x, y)) = m.arms[s] { let z = arm(s, -55.0, -95.0 + a).unwrap(); m.arms[s] = Some((x + wrap_angle(z.0 - x) * g, y + wrap_angle(z.1 - y) * g)); } } }
        }
    }
    m
}

#[derive(Clone, Debug, Deserialize)]
pub struct DanceArgs {
    pub style: String,
    pub from: f32,
    pub to: f32,
    /// أوقات الضربات بالإطارات؛ بدونها تنحسب من bpm.
    #[serde(default)] pub beats: Vec<f32>,
    #[serde(default)] pub bpm: Option<f32>,
    #[serde(default)] pub strength: Option<f32>,
    /// يبدي من نص الرقصة (حتى جماعة ما يرقصون نسخة وحدة)
    #[serde(default)] pub phase: f32,
}

pub fn dance(doc: &mut Document, who: Option<&str>, a: &DanceArgs) -> Result<usize, String> {
    if !DANCES.iter().any(|d| d.0 == a.style) { return Err(format!("رقصة غير معروفة: {}. الموجود: {}", a.style, DANCES.iter().map(|d| d.0).collect::<Vec<_>>().join("، "))); }
    let from = a.from.max(0.0).round();
    let n = (a.to - from).round() as i64 + 1;
    if n < 4 { return Err("المدة قصيرة".into()); }
    let p = puppet(doc, who, from)?;
    let fps = doc.fps.max(1) as f32;
    let mut bt: Vec<f32> = a.beats.iter().copied().filter(|b| b.is_finite()).collect();
    bt.sort_by(f32::total_cmp); bt.dedup_by(|x, y| (*x - *y).abs() < 2.0);
    if bt.len() < 2 { let s = fps * 60.0 / a.bpm.unwrap_or(110.0).clamp(50.0, 220.0); bt = (0..).map(|i| from + i as f32 * s).take_while(|x| *x <= a.to + 2.0 * s).collect(); }
    // سرعة عالية: نرقص على كل ضربتين حتى الحركة تبقى واضحة
    let gap = (bt[bt.len() - 1] - bt[0]) / (bt.len() - 1) as f32;
    let slow = if fps * 60.0 / gap > 150.0 { 0.5 } else { 1.0 };
    let beat = |f: f32| -> f32 {
        let i = bt.partition_point(|x| *x <= f);
        (if i == 0 { (f - bt[0]) / gap } else if i >= bt.len() { (bt.len() - 1) as f32 + (f - bt[bt.len() - 1]) / gap } else { (i - 1) as f32 + (f - bt[i - 1]) / (bt[i] - bt[i - 1]) }) * slow
    };
    let k = a.strength.unwrap_or(1.0).clamp(0.1, 2.0);
    let lives = (0..n).map(|i| p.pose(doc, from + i as f32, &dance_at(&a.style, beat(from + i as f32) + a.phase + 8.0, k))).collect();
    Ok(lay(doc, lives, from, &Default::default(), None, true, true).1)
}

// ---------------------------------------------------------------- نقل الحركة
/// حركة شخصية بمقاس محايد (طول الرجل = 1) تنلبس أي شخصية ثانية، حتى بمشروع ثاني.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Motion { pub fps: u32, pub facing: f32, frames: Vec<Move> }

pub fn copy_motion(doc: &Document, who: Option<&str>, from: f32, to: f32) -> Result<Motion, String> {
    let p = puppet(doc, who, from)?;
    let b = crate::presets::base_world(doc);
    let g = p.gauge(doc, &b).ok_or("هالشخصية ما بيها رجلين نقيس عليها")?;
    let n = (to.min(doc.frames as f32 - 1.0) - from).round().max(1.0) as usize + 1;
    let frames = (0..n).map(|i| { let w = crate::render::frame_ctx(doc, from + i as f32).world; p.measure(doc, &b, &w, &g) }).collect();
    Ok(Motion { fps: doc.fps, facing: p.dir, frames })
}

pub fn paste_motion(doc: &mut Document, who: Option<&str>, m: &Motion, at: f32) -> Result<usize, String> {
    if m.frames.len() < 2 { return Err("الحركة فاضية".into()); }
    let p = puppet(doc, who, at)?;
    let at = at.max(0.0).round();
    let r = m.fps.max(1) as f32 / doc.fps.max(1) as f32;
    let n = ((m.frames.len() - 1) as f32 / r).round() as usize + 1;
    let flip = m.facing * p.dir < 0.0;
    let lives = (0..n).map(|i| {
        let x = i as f32 * r; let j = (x as usize).min(m.frames.len() - 1);
        let mut q = mix(&m.frames[j], &m.frames[(j + 1).min(m.frames.len() - 1)], x - j as f32);
        if flip { q = mirror(&q); }
        p.pose(doc, at + i as f32, &q)
    }).collect();
    Ok(lay(doc, lives, at, &Default::default(), None, false, at > 0.0).1)
}

/// تعديل الحركة المنسوخة قبل اللصق: قلب يمين/يسار، وتكبير أو تصغير عن أول إطار.
pub fn adjust(m: &Motion, flip: bool, amount: f32) -> Motion {
    let mut out = m.clone();
    let k = amount.clamp(0.0, 2.0);
    if let Some(first) = m.frames.first() {
        if k != 1.0 { for q in out.frames.iter_mut() { *q = mix(first, q, k); } }
    }
    if flip { for q in out.frames.iter_mut() { *q = mirror(q); } }
    out
}

fn mirror(m: &Move) -> Move {
    let a = |v: Option<(f32, f32)>| v.map(|(x, y)| (PI - x, PI - y));
    Move { hip: (-m.hip.0, m.hip.1), foot: [(-m.foot[1].0, m.foot[1].1), (-m.foot[0].0, m.foot[0].1)], knee: [-m.knee[1], -m.knee[0]], lean: -m.lean, head: -m.head, arms: [a(m.arms[1]), a(m.arms[0])] }
}
fn mix(a: &Move, b: &Move, u: f32) -> Move {
    let l = |x: f32, y: f32| x + (y - x) * u; let p = |x: (f32, f32), y: (f32, f32)| (l(x.0, y.0), l(x.1, y.1)); let w = |x: f32, y: f32| x + wrap_angle(y - x) * u;
    let arm = |i: usize| match (a.arms[i], b.arms[i]) { (Some(x), Some(y)) => Some((w(x.0, y.0), w(x.1, y.1))), (x, _) => x };
    Move { hip: p(a.hip, b.hip), foot: [p(a.foot[0], b.foot[0]), p(a.foot[1], b.foot[1])], knee: a.knee, lean: w(a.lean, b.lean), head: w(a.head, b.head), arms: [arm(0), arm(1)] }
}

// ---------------------------------------------------------------- بين شخصيتين
pub const SCENES: &[(&str, &str)] = &[("handshake", "مصافحة"), ("highfive", "كف بكف"), ("hug", "حضن"), ("push", "دفع"), ("pull", "سحب")];

#[derive(Clone, Debug, Deserialize)]
pub struct MeetArgs { pub kind: String, pub a: String, pub b: String, pub from: f32, #[serde(default)] pub seconds: Option<f32> }
#[derive(Clone, Debug, Default, Serialize)]
pub struct Met { pub from: u32, pub to: u32, pub keys: usize, /** أقل فراغ بين الإيد وهدفها بالبكسل */ pub gap: f32 }

/// خطوات تمشي مسافة: الورك ينتقل بنعومة وكل قدم تنرفع وتنحط بدورها، بدون زحلقة. المسافة بطول الرجل، و`u` من 0 إلى 1.
fn stepping(dist: f32, u: f32) -> Move {
    let n = (dist.abs() / 0.45).ceil().max(1.0) as i32 + 1; // آخر خطوة تضم القدمين
    let mut m = Move::default();
    let lead = if dist > 0.0 { 1usize } else { 0 };
    let t = u.clamp(0.0, 1.0) * n as f32;
    let place = |k: i32| dist * (k as f32 / (n - 1) as f32).min(1.0);
    for s in 0..2usize {
        // القدم s تتحرك بالخطوات الي ترتيبها يطابقها
        let mut x = 0.0; let mut y = 0.0;
        for k in 0..n {
            if (k % 2 == 0) != (s == lead) { continue; }
            let q = (t - k as f32).clamp(0.0, 1.0);
            if q > 0.0 { let to = place(k + 1); let from = x; x = from + (to - from) * smooth(q); if q < 1.0 { y = -(PI * q).sin() * 0.10; } }
        }
        m.foot[s] = (x, y);
    }
    m.hip = ((m.foot[0].0 + m.foot[1].0) * 0.5, 0.03 * (2.0 * PI * t).cos().abs() * if u > 0.0 && u < 1.0 { 1.0 } else { 0.0 });
    m.lean = 0.05 * dist.signum() * (PI * u.clamp(0.0, 1.0)).sin();
    m
}

struct Side { p: Puppet, len: f32, bones: std::collections::BTreeSet<Id> }

pub fn meet(doc: &mut Document, a: &MeetArgs) -> Result<Met, String> {
    if !SCENES.iter().any(|s| s.0 == a.kind) { return Err(format!("مشهد غير معروف: {}", a.kind)); }
    let from = a.from.max(0.0).round();
    let bones = |w: &str| crate::cast::bones_of(doc, Some(w))?.ok_or("المشهد يحتاج شخصيتين".to_string());
    let (ba, bb) = (bones(&a.a)?, bones(&a.b)?);
    if ba == bb { return Err("اختار شخصيتين مختلفات".into()); }
    let rest = crate::presets::base_world(doc);
    let mk = |w: &str, b: std::collections::BTreeSet<Id>| -> Result<Side, String> {
        let p = puppet(doc, Some(w), from)?;
        if p.arms.iter().all(|x| x.is_none()) { return Err(format!("«{w}» ما بيها إيدين")); }
        let len = p.gauge(doc, &rest).map_or(doc.height as f32 * 0.25, |g| g.len);
        Ok(Side { p, len, bones: b })
    };
    let mut s = [mk(&a.a, ba)?, mk(&a.b, bb)?];
    let base = evaluate_keys(doc, from).locals;
    let w0 = crate::rig::world(doc, &base);
    let mid = |p: &Puppet| { let v: Vec<(f32, f32)> = p.arms.iter().flatten().filter_map(|x| doc.bone_index(x.upper)).map(|i| (w0[i].tx, w0[i].ty)).collect(); let n = v.len() as f32; (v.iter().map(|x| x.0).sum::<f32>() / n, v.iter().map(|x| x.1).sum::<f32>() / n) };
    // الأول يسار دائماً
    let swap = mid(&s[0].p).0 > mid(&s[1].p).0;
    if swap { s.swap(0, 1); }
    let (ma, mb) = (mid(&s[0].p), mid(&s[1].p));
    let reach = |s: &Side, side: usize| -> Option<(usize, usize, f32, f32)> { let x = s.p.arms[side].or(s.p.arms[1 - side])?; let (u, f) = (doc.bone_index(x.upper)?, doc.bone_index(x.fore?)?); let e = w0[f].apply(x.tip, 0.0); Some((u, f, x.tip, (w0[f].tx - w0[u].tx).hypot(w0[f].ty - w0[u].ty) + (e.0 - w0[f].tx).hypot(e.1 - w0[f].ty))) };
    // الإيد القريبة من الثاني
    let (na, nb) = (reach(&s[0], 1).ok_or("الإيد بدون ساعد")?, reach(&s[1], 0).ok_or("الإيد بدون ساعد")?);
    let (la, lb) = (na.3, nb.3);
    let width = |s: &Side, y: f32, right: bool| surface(doc, &s.bones, s.p.arms.iter().flatten().map(|x| x.upper).collect(), from, y, right);
    let gap = mb.0 - ma.0;
    let chest = (ma.1.max(mb.1)) + 0.35 * la.min(lb);
    let near = |s: &Side, m: (f32, f32), right: bool| width(s, chest, right).unwrap_or(m.0);
    let (ea, eb) = (near(&s[0], ma, true), near(&s[1], mb, false));
    let want = match a.kind.as_str() {
        "hug" => (gap - (eb - ea)).max(0.0) * 0.97,
        "push" => (gap - (eb - ea)).max(0.0) + 0.62 * la,
        _ => 0.80 * (la + lb),
    };
    // المقتربين: الدفع يقرب الأول بس (صاحب الدفعة)، والباقي نص بنص
    let need = if a.kind == "hug" || gap > want { gap - want } else { 0.0 };
    let pusher = if swap { 1 } else { 0 };
    let share = if a.kind == "push" { if pusher == 0 { [need, 0.0] } else { [0.0, need] } } else { [need * 0.5, need * 0.5] };
    let fps = doc.fps.max(1) as f32;
    let walk = [share[0] / s[0].len, -share[1] / s[1].len];
    let steps = walk.iter().map(|w| (w.abs() / 0.45).ceil() + 1.0).fold(0.0, f32::max);
    let na_f = if need > 2.0 { (steps * 0.32 * fps).round().max(6.0) } else { 0.0 };
    let act = (a.seconds.unwrap_or(match a.kind.as_str() { "hug" => 2.2, "push" => 1.6, "highfive" => 1.1, _ => 2.0 }).clamp(0.6, 20.0) * fps).round();
    let n = (na_f + act) as usize + 1;
    let (cxa, cxb) = (ma.0 + share[0], mb.0 - share[1]);
    let mut met = Met { from: from as u32, gap: f32::MAX, ..Default::default() };
    let mut lives = Vec::with_capacity(n);
    for i in 0..n {
        let f = from + i as f32;
        let base = evaluate_keys(doc, f).locals;
        let mut l = base.clone();
        let t = (i as f32 - na_f) / act; // 0..1 المشهد نفسه
        let sec = (i as f32 - na_f).max(0.0) / fps; let left = (n - 1 - i) as f32 / fps;
        let hold = smooth(sec / 0.4) * smooth(left / 0.45);
        let mut out = Live::default();
        // الجسمين
        let u = if na_f > 0.0 { i as f32 / na_f } else { 1.0 };
        let mut mv = [stepping(walk[0], u), stepping(walk[1], u)];
        let hit = smooth((sec - 0.35) / 0.12); // لحظة الدفعة
        match a.kind.as_str() {
            "hug" => for (k, d) in [(0, 1.0), (1, -1.0)] { mv[k].lean += 0.10 * d * hold; mv[k].head += 0.10 * d * hold + 0.03 * (sec * 4.0).sin() * hold; mv[k].hip.1 += 0.02 * hold; },
            "push" => {
                let (v, d) = (1 - pusher, if pusher == 0 { 1.0 } else { -1.0 });
                mv[pusher].lean += d * (0.22 * hit * smooth(left / 0.5) - 0.10 * smooth(sec / 0.3) * (1.0 - hit));
                mv[pusher].hip.1 += 0.05 * hold;
                let back = stepping(d * 0.75, ((sec - 0.4) / 0.7).clamp(0.0, 1.0));
                let w = &mut mv[v];
                w.foot = back.foot; w.hip = back.hip;
                w.lean += d * 0.32 * hit * smooth(1.0 - (sec - 0.55) / 0.6); w.head += d * 0.45 * hit * smooth(1.0 - (sec - 0.5) / 0.6);
                let fl = 0.9 * hit * smooth(1.0 - (sec - 0.6) / 0.5);
                if fl > 0.02 { let w0 = crate::rig::world(doc, &base); for q in 0..2 { if let Some((au, af)) = s[v].p.arm_now(doc, &w0, q) { let o = if q == 0 { PI + 0.5 } else { -0.5 }; mv[v].arms[q] = Some((au + wrap_angle(o - au) * fl, af + wrap_angle(o - af) * fl)); } } }
            }
            "highfive" => for (k, d) in [(0, 1.0), (1, -1.0)] { mv[k].lean += d * 0.06 * hold; },
            "pull" => {
                // صاحب السحبة يرجع ويميل لورا، والثاني ينسحب وياه
                let d = if pusher == 0 { 1.0 } else { -1.0 };
                let step = stepping(-d * 0.6, ((sec - 0.5) / 1.1).clamp(0.0, 1.0));
                for k in 0..2 { if sec > 0.5 { mv[k].foot = step.foot; mv[k].hip = step.hip; } }
                mv[pusher].lean += -d * 0.26 * hold; mv[1 - pusher].lean += -d * 0.18 * hold; mv[1 - pusher].head += d * 0.12 * hold;
            }
            _ => for (k, d) in [(0, 1.0), (1, -1.0)] { mv[k].lean += d * 0.05 * hold; mv[k].head += d * 0.05 * (sec * 7.0).sin() * hold; },
        }
        for k in 0..2 { merge(&mut out, s[k].p.pose_on(doc, &base, &mut l, &mv[k])); }
        // الإيدين على أهدافها بعد ما ثبت الجسم
        let mid_x = (cxa + cxb) * 0.5;
        let mut hand = |k: usize, side: usize, goal: (f32, f32), g: f32, out: &mut Live, l: &mut Vec<Local>| {
            let Some(x) = s[k].p.arms[side] else { return };
            let (Some(up), Some(fo)) = (doc.bone_index(x.upper), x.fore.and_then(|f| doc.bone_index(f))) else { return };
            if g <= 0.0 { return; }
            let w = crate::rig::world(doc, l);
            let now = w[fo].apply(x.tip, 0.0);
            // قوس ناعم من مكان الإيد للهدف
            let to = (now.0 + (goal.0 - now.0) * g, now.1 + (goal.1 - now.1) * g);
            // الكوع ينزل لجوه
            let d = (to.0 - w[up].tx, to.1 - w[up].ty);
            two_bone(doc, l, up, fo, (x.tip, 0.0), to, if d.0 > 0.0 { 1.0 } else { -1.0 });
            let w = crate::rig::world(doc, l);
            let e = w[fo].apply(x.tip, 0.0);
            if g > 0.98 { met.gap = met.gap.min((e.0 - goal.0).hypot(e.1 - goal.1)); }
            merge(out, Live { bones: vec![(x.upper, Channel::Rot, l[up].rot), (doc.bones[fo].id, Channel::Rot, l[fo].rot)], ..Default::default() });
        };
        match a.kind.as_str() {
            "handshake" => {
                let shake = (sec - 0.45).max(0.0); let env = if shake > 0.0 && shake < act / fps - 1.0 { 1.0 } else { 0.0 };
                let y = chest + (shake * 2.0 * PI * 2.2).sin() * 0.07 * la * env * smooth(shake / 0.15);
                hand(0, 1, (mid_x, y), hold, &mut out, &mut l); hand(1, 0, (mid_x, y), hold, &mut out, &mut l);
            }
            "pull" => {
                let d = if pusher == 0 { 1.0 } else { -1.0 };
                let gone = smooth(((sec - 0.5) / 1.1).clamp(0.0, 1.0));
                let goal = (mid_x - d * 0.6 * s[pusher].len * gone, chest);
                hand(0, 1, goal, hold, &mut out, &mut l); hand(1, 0, goal, hold, &mut out, &mut l);
            }
            "highfive" => {
                let y = ma.1.min(mb.1) - 0.45 * la.min(lb);
                // يرجعون الإيد لورا وبعدها تصفگ
                let clap = smooth((sec - 0.35) / 0.12); let off = (1.0 - clap) * 0.28 * la.min(lb);
                hand(0, 1, (mid_x - off, y), hold, &mut out, &mut l); hand(1, 0, (mid_x + off, y), hold, &mut out, &mut l);
            }
            "hug" => {
                // الإيد تلف وتوگف على ظهر الثاني، ما تدخل بيه
                let (fa, fb) = (width(&s[0], chest, false).unwrap_or(ma.0) + share[0], width(&s[1], chest, true).unwrap_or(mb.0) - share[1]);
                let pat = (sec * 2.0 * PI * 1.3).sin().max(0.0) * 0.03 * la;
                for q in 0..2 { let dy = if q == 0 { -0.12 } else { 0.12 } * la; hand(0, q, (fb - 0.06 * la, chest + dy + pat), hold, &mut out, &mut l); hand(1, q, (fa + 0.06 * lb, chest - dy + pat), hold, &mut out, &mut l); }
            }
            _ => {
                let d = if pusher == 0 { 1.0 } else { -1.0 };
                let edge = if pusher == 0 { eb } else { ea };
                let out_x = edge - d * (1.0 - hit) * 0.25 * la + d * 0.10 * la * hit;
                let g = smooth(sec / 0.3) * smooth(1.0 - (sec - 0.75) / 0.4);
                for q in 0..2 { let dy = if q == 0 { -0.06 } else { 0.10 } * la; hand(pusher, q, (out_x, chest + dy), g, &mut out, &mut l); }
            }
        }
        let _ = t;
        let moved: Vec<Id> = s.iter().flat_map(|x| x.p.arms.iter().flatten().flat_map(|a| [Some(a.upper), a.fore]).flatten()).collect();
        for k in 0..2 { s[k].p.attach(doc, &l, &rest, &moved, &mut out); }
        lives.push(out);
    }
    let (to, keys) = lay(doc, lives, from, &Default::default(), None, false, false);
    met.to = to as u32; met.keys = keys;
    if met.gap == f32::MAX { met.gap = 0.0; }
    Ok(met)
}

fn merge(out: &mut Live, b: Live) { for x in b.bones { out.bones.retain(|y| !(y.0 == x.0 && y.1 == x.1)); out.bones.push(x); } }

/// حافة جسم الشخصية (بدون إيديها) بارتفاع معين: وين توگف الإيد الي تلمسها.
fn surface(doc: &Document, bones: &std::collections::BTreeSet<Id>, arms: Vec<Id>, frame: f32, y: f32, right: bool) -> Option<f32> {
    let mut arm: std::collections::BTreeSet<Id> = arms.into_iter().collect();
    loop { let n = arm.len(); for b in &doc.bones { if b.parent.is_some_and(|p| arm.contains(&p)) { arm.insert(b.id); } } if arm.len() == n { break; } }
    let ctx = crate::render::frame_ctx(doc, frame);
    let mut best: Option<f32> = None;
    for (li, l) in doc.layers.iter().enumerate() {
        if !l.visible || ctx.pose.layer_opacity[li] < 0.05 { continue; }
        let inf = crate::intel::layer_influence(l).0;
        if inf.is_empty() || !inf.iter().any(|b| bones.contains(b)) || inf.iter().any(|b| arm.contains(b)) { continue; }
        for sh in crate::render::layer_shapes(doc, &ctx, li, frame.max(0.0) as u32, None) {
            for i in 0..sh.len() {
                let (p, q) = (sh[i], sh[(i + 1) % sh.len()]);
                if (p.1 - y) * (q.1 - y) > 0.0 || (p.1 - q.1).abs() < 1e-3 { continue; }
                let x = p.0 + (q.0 - p.0) * (y - p.1) / (q.1 - p.1);
                best = Some(best.map_or(x, |b| if right { b.max(x) } else { b.min(x) }));
            }
        }
    }
    best
}

// ---------------------------------------------------------------- قياس الشخصية
/// مقاييس وضع الرسم: طول الرجل، ومكان الورك والقدمين.
pub(crate) struct Gauge { pub len: f32, hip: (f32, f32), foot: [Option<(f32, f32)>; 2] }

impl Puppet {
    fn leg_at(&self, doc: &Document, w: &[Affine], side: usize) -> Option<((f32, f32), (f32, f32), (f32, f32))> {
        let k = if self.legs.len() == 2 { side } else if (self.dir > 0.0) == (side == 1) { 0 } else { return None };
        let (t, s, g) = self.leg(doc, k)?;
        Some(((w[t].tx, w[t].ty), (w[s].tx, w[s].ty), w[s].apply(g.0, g.1)))
    }
    pub(crate) fn gauge(&self, doc: &Document, w: &[Affine]) -> Option<Gauge> {
        let v: Vec<_> = (0..2).map(|s| self.leg_at(doc, w, s)).collect();
        let on: Vec<_> = v.iter().flatten().collect();
        if on.is_empty() { return None; }
        let n = on.len() as f32;
        let len = self.legs.iter().map(|g| g.len).fold(0.0, f32::max);
        Some(Gauge { len: len.max(1.0), hip: (on.iter().map(|x| x.0 .0).sum::<f32>() / n, on.iter().map(|x| x.0 .1).sum::<f32>() / n), foot: [v[0].map(|x| x.2), v[1].map(|x| x.2)] })
    }
    /// زاوية العضد والساعد على الشاشة.
    pub(crate) fn arm_now(&self, doc: &Document, w: &[Affine], side: usize) -> Option<(f32, f32)> {
        let a = self.arms[side]?; let (u, f) = (doc.bone_index(a.upper)?, doc.bone_index(a.fore?)?);
        let e = w[f].apply(a.tip.max(1.0), 0.0);
        Some(((w[f].ty - w[u].ty).atan2(w[f].tx - w[u].tx), (e.1 - w[f].ty).atan2(e.0 - w[f].tx)))
    }
    fn measure(&self, doc: &Document, b: &[Affine], w: &[Affine], g: &Gauge) -> Move {
        let mut m = Move::default();
        let d = |p: (f32, f32), z: (f32, f32)| ((p.0 - z.0) / g.len, (p.1 - z.1) / g.len);
        if let Some(n) = self.gauge(doc, w) { m.hip = d(n.hip, g.hip); }
        for s in 0..2 {
            if let (Some((h, k, f)), Some(z)) = (self.leg_at(doc, w, s), g.foot[s]) {
                m.foot[s] = d(f, z);
                let (x, y) = (f.0 - h.0, f.1 - h.1);
                m.knee[s] = (x * (k.1 - h.1) - y * (k.0 - h.0)) / x.hypot(y).max(1e-3) / g.len;
            } else { m.foot[s] = if self.legs.len() == 2 { (0.0, 0.0) } else { m.foot[1 - s] }; }
            m.arms[s] = self.arm_now(doc, w, s);
        }
        let turn = |id: Option<Id>| id.and_then(|i| doc.bone_index(i)).map_or(0.0, |i| { let a = |m: &Affine| m.b.atan2(m.a); let v = a(&w[i]) - a(&b[i]); wrap_angle(v) });
        m.lean = turn(self.chest); m.head = turn(self.head);
        m
    }
}

// ---------------------------------------------------------------- أي رسمة تتحرك بالهوا
/// سلسلة عظام بنوابض جوه طبقة (شجرة، علم، ستارة، خصلة) حتى تميل ويا هوا المشهد وترجع. `hold`: الجهة الثابتة.
pub fn sway_bones(doc: &mut Document, layer: Id, b: [f32; 4], hold: &str, parts: usize) -> Result<Vec<Id>, String> {
    let l = doc.layer(layer).ok_or("الطبقة غير موجودة")?;
    if l.locked { return Err("الطبقة مقفلة".into()); }
    let (name, parent) = (l.name.clone(), l.bone);
    let (cx, cy) = ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5);
    let (a, z) = match hold { "top" => ((cx, b[1]), (cx, b[3])), "left" => ((b[0], cy), (b[2], cy)), "right" => ((b[2], cy), (b[0], cy)), "bottom" => ((cx, b[3]), (cx, b[1])), _ => return Err(format!("جهة غير معروفة: {hold}")) };
    let len = (z.0 - a.0).hypot(z.1 - a.1);
    if len < 4.0 { return Err("الرسمة صغيرة هواية".into()); }
    let n = parts.clamp(2, 8);
    let w = crate::rig::world(doc, &crate::rig::rest_locals(doc));
    let mut at = a; let mut rot = (z.1 - a.1).atan2(z.0 - a.0);
    if let Some(m) = parent.and_then(|p| doc.bone_index(p)).map(|i| w[i]) {
        let i = m.invert().ok_or("عظمة الطبقة مسطحة")?;
        let e = i.apply(z.0, z.1); at = i.apply(a.0, a.1); rot = (e.1 - at.1).atan2(e.0 - at.0);
    }
    let seg = len / n as f32;
    let hanging = hold == "top";
    let mut ids = vec![]; let mut up = parent;
    for k in 0..n {
        let id = doc.next_id; doc.next_id += 1;
        let (x, y, r) = if k == 0 { (at.0, at.1, rot) } else { (seg, 0.0, 0.0) };
        doc.bones.push(Bone { id, name: format!("هوا {name} {}", k + 1), parent: up, x, y, rot: r, sx: 1.0, sy: 1.0, length: seg, color: 0xFF4CC9F0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
        let fid = doc.next_id; doc.next_id += 1;
        // الجذع أصلب من الأطراف
        let u = k as f32 / (n - 1) as f32;
        doc.fx.push(crate::fx::Fx::Spring { id: fid, bone: id, stiffness: (if hanging { 0.14 } else { 0.2 }) * (1.0 - 0.5 * u), damping: 0.16, gravity: 0.0, wind: 0.0, influence: 0.25 + 0.45 * u, collide: false });
        ids.push(id); up = Some(id);
    }
    Ok(ids)
}
