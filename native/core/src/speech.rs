//! كلام مكتوب ← حركة فم: النص (عربي أو إنكليزي) يصير أشكال فم متتالية، وكل شكل ينربط بخيار من طبقة التبديل
//! حسب اسمه (AI، O، FV…)، وإذا الأسماء ما تدل (فم 1، فم 2) حسب قياس الرسمة نفسها.
use crate::model::{Document, SwitchSet};

/// شكل الفم.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mouth { Rest, Open, E, O, U, L, W, Closed, F, Th, Etc }
use Mouth::*;

impl Mouth {
    /// كلمات أسماء الخيارات الي تعنيه، بالأولوية.
    fn names(self) -> &'static [&'static str] {
        match self {
            Rest => &["rest", "neutral", "normal", "closed", "idle", "silent", "x", "mbp", "m", "b", "مسكر", "مغلق", "ساكت"],
            Open => &["ai", "a", "ah", "ahh", "aa", "ae", "open", "scream", "i", "مفتوح", "ا", "آ"],
            E => &["e", "eh", "ee", "eee", "ih", "i", "ae", "ي"],
            O => &["o", "oh", "aww", "aw", "oo", "ooo", "و"],
            U => &["u", "ou", "ooo", "oo", "uh", "w", "wq", "q", "o", "و"],
            L => &["l", "th", "ل"],
            W => &["wq", "w", "q", "u", "ooo", "oo", "ou", "o", "و"],
            Closed => &["mbp", "m", "b", "p", "closed", "rest", "neutral", "م", "ب", "مسكر", "مغلق"],
            F => &["fv", "f", "v", "ph", "ف"],
            Th => &["th", "t", "l", "ث"],
            Etc => &["etc", "cons", "consonants", "cdgknrsthyz", "s", "n", "t", "d", "g", "k", "c", "z"],
        }
    }
    /// بديل إذا الشكل مو موجود.
    fn next(self) -> &'static [Mouth] {
        match self {
            Rest => &[Closed, F, Etc], Open => &[E, O], E => &[Etc, Open], O => &[U, W, Open], U => &[W, O], L => &[Th, Etc, E],
            W => &[U, O], Closed => &[Rest, F, Etc], F => &[Closed, Etc, E], Th => &[L, Etc, E], Etc => &[E, Th, Rest],
        }
    }
    /// انفتاح الفم 0..1 (لعظمة الفك وللرسومات بدون أسماء).
    pub fn open(self) -> f32 {
        match self { Rest | Closed => 0.0, F => 0.15, Etc => 0.3, W => 0.35, U => 0.4, L | Th => 0.45, E => 0.55, O => 0.8, Open => 1.0 }
    }
    /// عرض الفم 0..1.
    fn wide(self) -> f32 {
        match self { U | W => 0.0, O => 0.25, Closed | Rest => 0.6, F | L | Th => 0.6, Open => 0.7, Etc => 0.85, E => 1.0 }
    }
    /// ما ينشال لما الوقت ضيق: تسكير الشفاه هو الي يخلي الحچي مقنع.
    fn strong(self) -> bool { matches!(self, Closed | F) }
}

/// حرف عربي (وفارسي مستعمل بالعراقي).
fn arabic(c: char) -> Option<(Mouth, f32)> {
    Some(match c {
        'ا' | 'أ' | 'آ' | 'ى' | 'ع' | 'ٱ' => (Open, 1.6), 'ح' | 'ه' | 'ة' | 'خ' => (Open, 0.9),
        'إ' | 'ي' | 'ئ' | 'ی' => (E, 1.4), 'و' | 'ؤ' => (U, 1.4),
        'ب' | 'م' | 'پ' => (Closed, 1.0), 'ف' | 'ڤ' => (F, 1.0), 'ل' => (L, 0.9), 'ث' | 'ذ' | 'ظ' => (Th, 1.0),
        'ء' => (Etc, 0.4),
        'ت' | 'ج' | 'د' | 'ر' | 'ز' | 'س' | 'ش' | 'ص' | 'ض' | 'ط' | 'غ' | 'ق' | 'ك' | 'ن' | 'چ' | 'گ' | 'ک' | 'ژ' => (Etc, 0.9),
        'َ' | 'ً' => (Open, 0.7), 'ِ' | 'ٍ' => (E, 0.7), 'ُ' | 'ٌ' => (U, 0.7),
        _ => return None,
    })
}
const VOWELS: &str = "اأآىعإيئیوؤَُِحهة";

fn latin(w: &[char], i: usize) -> (Mouth, f32, usize) {
    let two = |a: char, b: char| w[i] == a && w.get(i + 1) == Some(&b);
    for (a, b, m, t) in [('o', 'o', U, 1.8), ('o', 'u', U, 1.6), ('o', 'w', O, 1.6), ('o', 'a', O, 1.6), ('e', 'e', E, 1.8), ('e', 'a', E, 1.6), ('i', 'e', E, 1.5),
        ('a', 'i', Open, 1.6), ('a', 'y', E, 1.6), ('a', 'u', O, 1.6), ('a', 'w', O, 1.6), ('t', 'h', Th, 1.0), ('p', 'h', F, 1.0), ('w', 'h', W, 1.0),
        ('c', 'h', Etc, 1.0), ('s', 'h', Etc, 1.0), ('c', 'k', Etc, 0.8), ('n', 'g', Etc, 0.9), ('q', 'u', W, 1.0)] {
        if two(a, b) { return (m, t, 2); }
    }
    let c = w[i];
    // e ساكتة بآخر الكلمة (make)
    let quiet = c == 'e' && i + 1 == w.len() && w[..i].iter().filter(|c| "aeiouy".contains(**c)).count() > 0;
    let (m, t) = match c {
        _ if quiet => (Etc, 0.0),
        'a' => (Open, 1.4), 'i' | 'e' | 'é' => (E, 1.2), 'y' => (E, 1.0), 'o' => (O, 1.4), 'u' => (U, 1.3),
        'b' | 'm' | 'p' => (Closed, 1.0), 'f' | 'v' => (F, 1.0), 'l' => (L, 0.9), 'w' => (W, 1.0),
        'h' => (Open, 0.5), _ => (Etc, 0.8),
    };
    (m, t, 1)
}

/// النص ← أشكال فم بأوزان زمنية نسبية.
pub fn mouths(text: &str) -> Vec<(Mouth, f32)> {
    let mut out: Vec<(Mouth, f32)> = Vec::new();
    let mut push = |m: Mouth, t: f32| {
        if t <= 0.0 { return; }
        match out.last_mut() { Some(l) if l.0 == m => l.1 += t * 0.6, _ => out.push((m, t)) }
    };
    let all: Vec<char> = text.to_lowercase().chars().filter(|c| !"ـّْ\u{200f}\u{200e}".contains(*c)).collect();
    let mut i = 0;
    while i < all.len() {
        let c = all[i];
        if let Some((m, t)) = arabic(c) {
            // «و» و«ي» بأول الكلمة حروف مو مد
            let first = i == 0 || arabic(all[i - 1]).is_none();
            push(if c == 'و' && first { W } else { m }, if first && matches!(c, 'و' | 'ي') { 0.9 } else { t });
            // الحركات القصيرة ما تنكتب بالعربي: بين حرفين ساكنين اكو فتحة قصيرة
            if !VOWELS.contains(c) && c != 'ء' && all.get(i + 1).map_or(false, |n| arabic(*n).is_some() && !VOWELS.contains(*n)) { push(Open, 0.6); }
            i += 1;
        } else if c.is_ascii_digit() || ('٠'..='٩').contains(&c) {
            push(E, 1.0); push(Etc, 0.8); push(Open, 1.0); i += 1;
        } else if c.is_alphabetic() {
            let end = (i..all.len()).find(|&k| !all[k].is_alphabetic() || arabic(all[k]).is_some()).unwrap_or(all.len());
            let w = &all[i..end];
            let mut k = 0;
            while k < w.len() { let (m, t, n) = latin(w, k); push(m, t); k += n; }
            i = end;
        } else {
            match c { '.' | '!' | '?' | '؟' | '\n' | '…' => push(Rest, 4.0), ',' | '،' | ';' | '؛' | ':' | '-' => push(Rest, 2.2), _ => {} }
            i += 1;
        }
    }
    while out.last().map_or(false, |l| l.0 == Rest) { out.pop(); }
    while out.first().map_or(false, |l| l.0 == Rest) { out.remove(0); }
    out
}

/// طول الكلام الطبيعي بالثواني (تقريباً 12 وحدة بالثانية).
pub fn seconds(m: &[(Mouth, f32)]) -> f32 { m.iter().map(|x| x.1).sum::<f32>() / 12.0 }

/// أشكال الفم على الإطارات: (إطار، شكل). `amps` علو الصوت لكل إطار إذا اكو تسجيل: الكلام ينمد على الإطارات المسموعة بس، والسكوت فم مسكّر.
pub fn timeline(m: &[(Mouth, f32)], start: u32, frames: u32, fps: u32, amps: Option<&[f32]>) -> Vec<(u32, Mouth)> {
    let n = frames.max(1) as usize;
    let hold = ((fps as f32 / 12.0).round() as u32).max(1);
    let voiced: Vec<bool> = match amps {
        Some(a) => { let raw = |i: usize| a.get(i).map_or(false, |v| *v >= 0.08); (0..n).map(|i| raw(i) || (i > 0 && raw(i - 1) && raw(i + 1))).collect() }
        None => vec![true; n],
    };
    // ويا تسجيل، الوقفات تجي من الصوت نفسه مو من علامات الترقيم
    let m: Vec<(Mouth, f32)> = if amps.is_some() { m.iter().filter(|x| x.0 != Rest).cloned().collect() } else { m.to_vec() };
    let (total, count) = (m.iter().map(|x| x.1).sum::<f32>(), voiced.iter().filter(|v| **v).count());
    let mut raw: Vec<Mouth> = Vec::with_capacity(n);
    if total <= 0.0 || count == 0 { return vec![(start, Rest)]; }
    let (mut seen, mut k, mut acc) = (0usize, 0usize, 0.0f32);
    for v in &voiced {
        if !*v { raw.push(Rest); continue; }
        let at = (seen as f32 + 0.5) / count as f32 * total;
        while k + 1 < m.len() && acc + m[k].1 <= at { acc += m[k].1; k += 1; }
        raw.push(m[k].0);
        seen += 1;
    }
    // كل شكل يثبت مدة تنشاف (إطارين بـ24)، بس تسكير الشفاه ما يضيع
    let mut out: Vec<(u32, Mouth)> = Vec::new();
    for (i, v) in raw.iter().enumerate() {
        match out.last().copied() {
            Some((_, l)) if l == *v => {}
            Some((f, l)) if (i as u32) < f - start + hold => { if v.strong() && !l.strong() { let e = out.last_mut().unwrap(); e.1 = *v; let k = out.len(); if k > 1 && out[k - 2].1 == *v { out.pop(); } } }
            _ => out.push((start + i as u32, *v)),
        }
    }
    if out.last().map_or(true, |l| l.1 != Rest) { out.push((start + n as u32, Rest)); }
    out
}

fn tokens(name: &str) -> Vec<String> {
    let s: String = name.to_lowercase().chars().map(|c| match c { 'с' => 'c', 'а' => 'a', 'е' => 'e', 'о' => 'o', c => c }).collect();
    s.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(String::from).collect()
}

/// خيار كل شكل حسب الأسماء، وعدد الأشكال الي انعرفت بنفسها.
fn by_name(sw: &SwitchSet) -> (Vec<(Mouth, u32)>, usize) {
    let toks: Vec<Vec<String>> = sw.options.iter().map(|o| tokens(&o.name)).collect();
    let find = |m: Mouth| m.names().iter().find_map(|n| toks.iter().position(|t| t.iter().any(|x| x == n))).map(|i| i as u32);
    let all = [Rest, Open, E, O, U, L, W, Closed, F, Th, Etc];
    let mut direct: Vec<(Mouth, u32)> = all.iter().filter_map(|m| find(*m).map(|i| (*m, i))).collect();
    let mut used: Vec<u32> = direct.iter().map(|d| d.1).collect();
    used.sort(); used.dedup();
    let known = used.len();
    // خيار اسمه «mouth» نفسه هو الفم العادي الساكت
    if !direct.iter().any(|d| d.0 == Rest) {
        if let Some(i) = sw.options.iter().position(|o| mouthy(&o.name)) { direct.push((Rest, i as u32)); }
    }
    let get = |m: Mouth| direct.iter().find(|d| d.0 == m).map(|d| d.1);
    let out = all.iter().filter_map(|m| get(*m).or_else(|| m.next().iter().find_map(|x| get(*x))).map(|i| (*m, i))).collect();
    (out, known)
}

/// قياس الرسمة: (عرض، ارتفاع) لكل خيار بوضع الراحة.
fn sizes(doc: &Document, sw: &SwitchSet) -> Vec<Option<(f32, f32)>> {
    sw.options.iter().map(|o| {
        let (mut a, mut b) = ([f32::MAX; 2], [f32::MIN; 2]);
        for l in o.layers.iter().filter_map(|id| doc.layer(*id)) {
            for s in l.cells.first().map(|c| c.strokes.as_slice()).unwrap_or(&[]) {
                for p in &s.points { a[0] = a[0].min(p.x); a[1] = a[1].min(p.y); b[0] = b[0].max(p.x); b[1] = b[1].max(p.y); }
            }
            if let Some(i) = &l.image { if let Some(r) = i.regions.first() {
                let (w, h) = (r[2] * i.sx.abs() / 2.0, r[3] * i.sy.abs() / 2.0);
                a[0] = a[0].min(i.x - w); a[1] = a[1].min(i.y - h); b[0] = b[0].max(i.x + w); b[1] = b[1].max(i.y + h);
            } }
        }
        (b[0] > a[0] && b[1] >= a[1]).then(|| (b[0] - a[0], b[1] - a[1]))
    }).collect()
}

/// خيار كل شكل حسب انفتاح الرسمة وعرضها.
fn by_size(doc: &Document, sw: &SwitchSet) -> Option<Vec<(Mouth, u32)>> {
    let s = sizes(doc, sw);
    let have: Vec<(u32, f32, f32)> = s.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i as u32, v.0, v.1))).collect();
    if have.len() < 2 { return None; }
    let r = |f: &dyn Fn(&(u32, f32, f32)) -> f32| { let lo = have.iter().map(|x| f(x)).fold(f32::MAX, f32::min); let hi = have.iter().map(|x| f(x)).fold(f32::MIN, f32::max); (lo, (hi - lo).max(1e-3)) };
    let (h0, hr) = r(&|x| x.2); let (w0, wr) = r(&|x| x.1);
    if hr <= 1e-3 && wr <= 1e-3 { return None; }
    Some([Rest, Open, E, O, U, L, W, Closed, F, Th, Etc].iter().map(|m| {
        let best = have.iter().min_by(|a, b| {
            let d = |x: &(u32, f32, f32)| ((x.2 - h0) / hr - m.open()).abs() + 0.45 * ((x.1 - w0) / wr - m.wide()).abs();
            d(a).total_cmp(&d(b))
        }).unwrap();
        (*m, best.0)
    }).collect())
}

fn mouthy(name: &str) -> bool {
    let n = name.to_lowercase();
    ["mouth", "lip", "boca", "فم", "شفا", "حلگ", "phoneme", "mieng", "miệng", "talk"].iter().any(|k| n.contains(k))
}

/// أفواه المشروع الجاهزة للكلام: (طبقة التبديل، خيار كل شكل، انعرفت بالأسماء؟).
pub fn mouth_sets(doc: &Document) -> Vec<(crate::model::Id, Vec<(Mouth, u32)>, bool)> {
    doc.switches.iter().filter_map(|s| plan(doc, s, mouthy(&s.name)).map(|(m, n)| (s.id, m, n))).collect()
}

/// `sure`: المستخدم اختارها أو اسمها فم، فنقبل القياس. غير هذا لازم الأسماء تدل على 4 أشكال على الأقل.
pub fn plan(doc: &Document, sw: &SwitchSet, sure: bool) -> Option<(Vec<(Mouth, u32)>, bool)> {
    let (m, known) = by_name(sw);
    // خيارات هي بنفسها أفواه (الفم حسب جهة الراس) مو أشكال حچي
    let nested = sw.options.iter().filter(|o| mouthy(&o.name) && doc.switches.iter().any(|s| s.id != sw.id && s.name == o.name)).count() >= 2;
    if nested { return None; }
    if known >= 4 { return Some((m, true)); }
    if !sure { return None; }
    by_size(doc, sw).map(|m| (m, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn set(names: &[&str]) -> SwitchSet {
        SwitchSet { id: 1, name: "mouth".into(), options: names.iter().map(|n| crate::model::SwitchOption { name: n.to_string(), layers: vec![] }).collect(), keys: vec![], default: 0 }
    }
    #[test]
    fn arabic_and_english_words() {
        let k = |t: &str| mouths(t).iter().map(|m| m.0).collect::<Vec<_>>();
        assert_eq!(k("ماما"), [Closed, Open, Closed, Open]);
        assert_eq!(k("وين"), [W, E, Etc]);
        assert_eq!(k("كتب"), [Etc, Open, Etc, Open, Closed]);
        assert_eq!(k("phone"), [F, O, Etc], "e الساكتة ما تنحچي");
        assert_eq!(k("move"), [Closed, O, F]);
        assert_eq!(k("بوم، باب."), [Closed, U, Closed, Rest, Closed, Open, Closed]);
        assert!(mouths("...  ").is_empty());
    }
    #[test]
    fn option_names_from_real_files() {
        let pick = |s: &SwitchSet, m: Mouth| { let (p, _) = by_name(s); s.options[p.iter().find(|x| x.0 == m).unwrap().1 as usize].name.clone() };
        let bat = set(&["Open smile", "Scream", "F,V", "L", "O", "Ah", "Eh", "CONs", "Closed Neutral", "Closed Smile"]);
        assert_eq!([Open, E, O, F, L, Etc, Rest, Closed].map(|m| pick(&bat, m)), ["Ah", "Eh", "O", "F,V", "L", "CONs", "Closed Neutral", "Closed Neutral"]);
        let boy = set(&["mouth", "ai", "l", "e", "o", "u", "etc"]);
        assert_eq!([Open, E, U, W, Closed].map(|m| pick(&boy, m)), ["ai", "e", "u", "u", "mouth"]);
        let head = set(&["f, v", "th, l", "d, g, dg, k, n, ng", "ch, t", "b, m, p", "u, w, ou", "i, j, s, sh, z", "e, i", "o, ai", "r", "a", "rest"]);
        assert_eq!([F, L, Th, Closed, U, E, Rest].map(|m| pick(&head, m)), ["f, v", "th, l", "th, l", "b, m, p", "u, w, ou", "e, i", "rest"]);
    }
    #[test]
    fn timing_follows_recording_and_keeps_closed_lips() {
        let m = mouths("بابا ماما");
        let t = timeline(&m, 10, 24, 24, None);
        assert_eq!(t[0], (10, Closed)); assert_eq!(*t.last().unwrap(), (34, Rest));
        assert!(t.windows(2).all(|w| w[1].0 >= w[0].0 + 2 && w[0].1 != w[1].1), "{t:?}");
        assert_eq!(t.iter().filter(|x| x.1 == Closed).count(), 4, "كل باء وميم تسكّر الشفاه: {t:?}");
        // سكوت بالنص: الفم ينسد وقته
        let amps: Vec<f32> = (0..30).map(|i| if (10..20).contains(&i) { 0.0 } else { 0.7 }).collect();
        let t = timeline(&m, 0, 30, 24, Some(&amps));
        assert!(t.contains(&(10, Rest)), "{t:?}");
        assert!(t.iter().all(|x| !(11..20).contains(&x.0)), "{t:?}");
        // ضغط شديد: ماكو أقصر من إطارين
        let t = timeline(&mouths("mama papa bubble"), 0, 10, 24, None);
        assert!(t.windows(2).all(|w| w[1].0 >= w[0].0 + 2 || w[1].1 == Rest), "{t:?}");
    }
}
