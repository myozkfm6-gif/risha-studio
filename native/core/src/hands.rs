//! أصابعك من الكاميرا: شگد كل إصبع مفتوح، وأقرب رسمة إيد مرسومة بالشخصية (قبضة، تأشير، نصر…)، أو عظام أصابعها إذا موجودة.
use crate::model::*;

/// فتحة كل إصبع 0..1: الإبهام، السبابة، الوسطى، البنصر، الخنصر.
pub type Fingers = [f32; 5];

/// من 21 نقطة لليد (بنسبة الصورة). None إذا القراءة ناقصة.
pub fn fingers(p: &[[f32; 3]], aspect: f32) -> Option<Fingers> {
    if p.len() != 21 || p.iter().flatten().any(|v| !v.is_finite()) { return None; }
    let d = |a: usize, b: usize| { let (p, q) = (p[a], p[b]); (((p[0] - q[0]) * aspect).powi(2) + (p[1] - q[1]).powi(2) + ((p[2] - q[2]) * aspect).powi(2)).sqrt() };
    let palm = d(2, 17); if palm < 1e-4 { return None; }
    let mut o = [((d(4, 17) / palm - 0.7) / 0.3).clamp(0.0, 1.0), 0.0, 0.0, 0.0, 0.0];
    for (k, b) in [5, 9, 13, 17].into_iter().enumerate() { o[k + 1] = ((d(b + 3, 0) / d(b + 1, 0).max(1e-4) - 0.85) / 0.35).clamp(0.0, 1.0); }
    Some(o)
}

/// شكل الأصابع من اسم الرسمة (إنگليزي، إسباني، عربي). اسم ما نفهمه ما نستعمله.
pub fn shape_of(name: &str) -> Option<Fingers> {
    let n = name.to_lowercase(); let w: Vec<&str> = n.split(|c: char| !c.is_alphabetic()).filter(|x| !x.is_empty()).collect();
    let has = |k: &[&str]| w.iter().any(|x| k.contains(x));
    if has(&["cross", "crossed", "chest", "side", "back"]) { return None; }
    Some(if has(&["fist", "closed", "puño", "puno", "cerrado", "cerrada", "grab", "grip", "قبضة", "قبضه", "مسكرة"]) { [0.0; 5] }
        else if has(&["thumb", "thumbs", "pulgar", "like", "إبهام", "ابهام"]) { [1.0, 0.0, 0.0, 0.0, 0.0] }
        else if has(&["ok", "okay"]) { [0.4, 0.4, 1.0, 1.0, 1.0] }
        else if has(&["point", "pointing", "one", "index", "señalando", "apuntando", "تأشير", "يأشر", "سبابة"]) { [0.0, 1.0, 0.0, 0.0, 0.0] }
        else if has(&["peace", "victory", "two", "v", "نصر", "سلام"]) { [0.0, 1.0, 1.0, 0.0, 0.0] }
        else if has(&["three", "ثلاثة"]) { [0.0, 1.0, 1.0, 1.0, 0.0] }
        else if has(&["four", "أربعة", "اربعة"]) { [0.0, 1.0, 1.0, 1.0, 1.0] }
        else if has(&["rock", "horns"]) { [0.0, 1.0, 0.0, 0.0, 1.0] }
        else if has(&["open", "five", "palm", "flat", "spread", "abierto", "abierta", "stop", "كف", "مفتوحة"]) { [1.0; 5] }
        else if has(&["relaxed", "relax", "rest", "descanso", "normal", "natural", "عادية", "راحة"]) { [0.6, 0.6, 0.55, 0.5, 0.45] }
        else { return None; })
}

/// رسمات إيد وحدة: طبقة التبديل وخياراتها المفهومة.
#[derive(Clone, Debug, Default)]
pub struct Hand { pub switch: Option<(Id, Vec<(u32, Fingers)>)>, /// (عظمة، أي إصبع، إشارة الطوي)
    pub bones: Vec<(Id, usize, f32)> }

fn under(doc: &Document, b: Id, root: Id) -> bool { let mut c = Some(b); for _ in 0..256 { match c { Some(x) if x == root => return true, Some(x) => c = doc.bone(x).and_then(|b| b.parent), None => return false } } false }

/// يد الذراع `arm`: التبديل الي طبقاته ممسوكة بعظامها، وعظام أصابعها بالأسماء.
pub fn find(doc: &Document, arm: Id) -> Hand {
    let mut best: Option<(usize, (Id, Vec<(u32, Fingers)>))> = None;
    for s in &doc.switches {
        let mut seen: Vec<(u32, Fingers)> = vec![];
        for (i, o) in s.options.iter().enumerate() { if let Some(f) = shape_of(&o.name) { if !seen.iter().any(|x| x.1 == f) { seen.push((i as u32, f)); } } }
        if seen.len() < 2 { continue; }
        let (mut yes, mut no) = (0, 0);
        for l in s.options.iter().flat_map(|o| &o.layers).filter_map(|l| doc.layers.iter().find(|x| x.id == *l)) {
            let b = l.bone.or_else(|| l.cells.iter().flat_map(|c| &c.strokes).filter_map(|s| s.skin.as_ref()?.first()).map(|w| w.b0).find(|b| *b != 0));
            if let Some(b) = b { if under(doc, b, arm) { yes += 1 } else { no += 1 } }
        }
        if yes > no && best.as_ref().map_or(true, |b| seen.len() > b.0) { best = Some((seen.len(), (s.id, seen))); }
    }
    let mut h = Hand { switch: best.map(|b| b.1), bones: vec![] };
    let w = crate::presets::base_world(doc);
    let which = |n: &str| { let n = n.to_lowercase(); [&["thumb", "pulgar", "إبهام", "ابهام"][..], &["index", "سبابة"], &["middle", "وسطى"], &["ring", "بنصر"], &["pinky", "little", "خنصر"]].iter().position(|k| k.iter().any(|k| n.contains(k))) };
    let mut list: Vec<(usize, usize)> = doc.bones.iter().enumerate().filter(|(_, b)| b.length > 0.5 && under(doc, b.id, arm)).filter_map(|(i, b)| {
        // الإصبع: من اسمه، أو من اسم أبوه (المفصل الثاني)
        which(&b.name).or_else(|| b.parent.and_then(|p| doc.bone(p)).and_then(|p| which(&p.name))).or_else(|| b.name.to_lowercase().contains("finger").then_some(2)).map(|f| (i, f))
    }).collect();
    list.sort_by_key(|x| x.1);
    let thumb = list.iter().find(|x| x.1 == 0).map(|x| (w[x.0].tx, w[x.0].ty));
    for &(i, f) in &list {
        // الأصابع تنطوي صوب الإبهام (بطن الكف)، والإبهام صوب الأصابع
        let dir = w[i].apply(doc.bones[i].length, 0.0); let d = (dir.0 - w[i].tx, dir.1 - w[i].ty);
        let to = if f == 0 { list.iter().find(|x| x.1 != 0).map(|x| (w[x.0].tx, w[x.0].ty)) } else { thumb };
        let s = to.map_or(1.0, |t| if d.0 * (t.1 - w[i].ty) - d.1 * (t.0 - w[i].tx) >= 0.0 { 1.0 } else { -1.0 });
        h.bones.push((doc.bones[i].id, f, s));
    }
    h
}

/// أقرب رسمة لأصابعك، والحالية تبقى إلا إذا غيرها أوضح.
pub fn choose(list: &[(u32, Fingers)], f: &Fingers, now: Option<u32>) -> u32 {
    let cost = |x: &(u32, Fingers)| x.1.iter().zip(f).zip([0.7, 1.0, 1.0, 1.0, 0.9]).map(|((a, b), k)| (a - b).powi(2) * k).sum::<f32>() - if Some(x.0) == now { 0.25 } else { 0.0 };
    list.iter().min_by(|a, b| cost(a).total_cmp(&cost(b))).map_or(0, |x| x.0)
}
