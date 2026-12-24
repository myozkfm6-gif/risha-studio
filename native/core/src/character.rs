//! فهم الشخصية: تحليل الطبقات (الاسم + الشكل + الموقع + العلاقات) لتحديد الأجزاء ونوع الشخصية.
//! النتيجة اقتراحات بدرجة ثقة؛ الغامض يُعرض للمستخدم ولا يُربط بصمت.
use crate::model::*;
use crate::render;
use serde::Serialize;

/// هندسة جزء بوضع الراحة.
#[derive(Clone, Debug, Serialize)]
pub struct PartGeom {
    pub layer: Id,
    pub bbox: [f32; 4],
    pub cx: f32,
    pub cy: f32,
    pub area: f32,
    /// المحور الرئيسي (اتجاه الاستطالة) بالراديان، ونسبة الاستطالة.
    pub axis: f32,
    pub elong: f32,
    /// طرفا المحور الرئيسي.
    pub ends: [[f32; 2]; 2],
    #[serde(skip)]
    pub pts: Vec<(f32, f32)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PartGuess {
    pub layer: Id,
    pub name: String,
    pub part: String,
    pub confidence: f32,
    /// من أين جاء الاستنتاج: name | shape | user
    pub source: String,
    /// بدائل عند الغموض.
    pub alternatives: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Analysis {
    pub kind: String,
    pub kind_confidence: f32,
    pub parts: Vec<PartGuess>,
    pub ambiguous: Vec<Id>,
    pub notes: Vec<String>,
    pub flat_image: bool,
}

/// كل الأنواع المدعومة.
pub const KINDS: [&str; 16] = [
    "human", "dog", "cat", "bird", "horse", "fish", "snake", "dragon", "fantasy", "cartoon", "robot", "monster", "insect", "quadruped",
    "custom", "object",
];

/// نقاط محتوى الطبقة بوضع الراحة (للتحليل).
pub fn layer_points(doc: &Document, layer: &Layer) -> Vec<(f32, f32)> {
    let ctx = render::frame_ctx(doc, -1.0);
    let mut pts = vec![];
    match layer.kind {
        LayerKind::Draw => {
            for c in layer.cells.iter().take(1) {
                for s in &c.strokes {
                    for (x, y, _) in render::posed_points(doc, &ctx, layer, s) {
                        pts.push((x, y));
                    }
                }
            }
        }
        LayerKind::Image => {
            if let Some(img) = &layer.image {
                if let Some(r) = render::region_of(img, None) {
                    let m = render::image_matrix(doc, &ctx, layer, img, r);
                    // شبكة نقاط على مستطيل الصورة (تقريب للشكل المعتم: الحدود)
                    for i in 0..=8 {
                        for j in 0..=8 {
                            pts.push(m.apply(r[2] * i as f32 / 8.0, r[3] * j as f32 / 8.0));
                        }
                    }
                }
            }
        }
    }
    pts
}

pub fn geometry(doc: &Document, layer: &Layer) -> Option<PartGeom> {
    let pts = layer_points(doc, layer);
    if pts.len() < 2 {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let (mut sx, mut sy) = (0.0, 0.0);
    for &(x, y) in &pts {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
        sx += x;
        sy += y;
    }
    let n = pts.len() as f32;
    let (mx, my) = (sx / n, sy / n);
    let (mut cxx, mut cyy, mut cxy) = (0.0, 0.0, 0.0);
    for &(x, y) in &pts {
        cxx += (x - mx) * (x - mx);
        cyy += (y - my) * (y - my);
        cxy += (x - mx) * (y - my);
    }
    let axis = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
    let tr = cxx + cyy;
    let det = cxx * cyy - cxy * cxy;
    let disc = ((tr * tr / 4.0) - det).max(0.0).sqrt();
    let (l1, l2) = (tr / 2.0 + disc, (tr / 2.0 - disc).max(1e-6));
    let elong = (l1 / l2).sqrt();
    let (dx, dy) = (axis.cos(), axis.sin());
    let (mut tmin, mut tmax) = (f32::MAX, f32::MIN);
    for &(x, y) in &pts {
        let t = (x - mx) * dx + (y - my) * dy;
        tmin = tmin.min(t);
        tmax = tmax.max(t);
    }
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    Some(PartGeom {
        layer: layer.id,
        bbox: [x0, y0, x1, y1],
        cx,
        cy,
        area: ((x1 - x0) * (y1 - y0)).max(1.0),
        axis,
        elong,
        ends: [[mx + dx * tmin, my + dy * tmin], [mx + dx * tmax, my + dy * tmax]],
        pts,
    })
}

fn norm(s: &str) -> String {
    // camelCase → كلمات، وتوحيد الفواصل
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = ch.is_lowercase();
        if ch == '_' || ch == '-' || ch == '.' || ch == '/' {
            out.push(' ');
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out.replace('أ', "ا").replace('إ', "ا").replace('ى', "ي").replace('ة', "ه")
}

fn has(words: &[&str], toks: &[String], s: &str) -> bool {
    words.iter().any(|w| toks.iter().any(|t| t == w) || (w.chars().count() > 3 && s.contains(w)))
}

/// جانب من الاسم: _l / left / يسار.
fn side_of(toks: &[String], s: &str) -> Option<char> {
    if has(&["l", "left", "lft", "يسار", "يسرى", "اليسرى", "اليسار", "يسري"], toks, s) {
        Some('l')
    } else if has(&["r", "right", "rgt", "يمين", "يمنى", "اليمنى", "اليمين", "يمني"], toks, s) {
        Some('r')
    } else {
        None
    }
}

/// استنتاج الجزء من اسم الطبقة. يرجع (الجزء، الثقة).
pub fn part_from_name(name: &str) -> Option<(String, f32)> {
    let s = norm(name);
    let toks: Vec<String> = s.split_whitespace().map(String::from).collect();
    let side = side_of(&toks, &s);
    let sfx = |base: &str| match side {
        Some(c) => format!("{base}_{c}"),
        None => base.to_string(),
    };
    let front = has(&["front", "fore", "امامي", "الامامي", "امامية"], &toks, &s);
    let back = has(&["back", "hind", "rear", "خلفي", "الخلفي", "خلفية"], &toks, &s);
    let upper = has(&["upper", "top", "thigh", "علوي", "فخذ", "عضد", "upperarm"], &toks, &s);
    let lower = has(&["lower", "bottom", "shin", "calf", "forearm", "سفلي", "ساعد", "ساق"], &toks, &s);
    let pick = |p: String, c: f32| Some((p, c));
    if has(&["tail", "ذيل", "ذنب"], &toks, &s) { return pick("tail".into(), 0.95); }
    if has(&["wing", "wings", "جناح", "اجنحه"], &toks, &s) { return pick(sfx("wing"), 0.95); }
    if has(&["beak", "bill", "منقار"], &toks, &s) { return pick("beak".into(), 0.95); }
    if has(&["fin", "زعنفه"], &toks, &s) { return pick(sfx("fin"), 0.9); }
    if has(&["horn", "horns", "قرن", "قرون"], &toks, &s) { return pick(sfx("horn"), 0.9); }
    if has(&["eyebrow", "brow", "حاجب"], &toks, &s) { return pick(sfx("eyebrow"), 0.9); }
    if has(&["eye", "eyes", "pupil", "عين", "عيون", "بؤبؤ"], &toks, &s) { return pick(sfx("eye"), 0.9); }
    if has(&["mouth", "lips", "فم", "شفاه"], &toks, &s) { return pick("mouth".into(), 0.9); }
    if has(&["jaw", "فك"], &toks, &s) { return pick("jaw".into(), 0.9); }
    if has(&["nose", "snout", "muzzle", "انف", "خطم"], &toks, &s) { return pick("nose".into(), 0.85); }
    if has(&["ear", "ears", "اذن", "اذان"], &toks, &s) { return pick(sfx("ear"), 0.9); }
    if has(&["hair", "fringe", "bangs", "شعر", "غره"], &toks, &s) { return pick("hair".into(), 0.85); }
    if has(&["head", "face", "skull", "راس", "وجه"], &toks, &s) { return pick("head".into(), 0.95); }
    if has(&["neck", "رقبه"], &toks, &s) { return pick("neck".into(), 0.9); }
    if has(&["finger", "fingers", "thumb", "اصبع", "اصابع", "ابهام"], &toks, &s) { return pick(sfx("finger"), 0.85); }
    if has(&["hand", "palm", "fist", "glove", "كف", "قبضه"], &toks, &s) { return pick(sfx("hand"), 0.9); }
    if has(&["foot", "feet", "paw", "shoe", "boot", "hoof", "قدم", "مخلب", "حافر", "حذاء"], &toks, &s) {
        if front { return pick(sfx("paw_front"), 0.85); }
        if back { return pick(sfx("paw_back"), 0.85); }
        return pick(sfx("foot"), 0.9);
    }
    if has(&["leg", "legs", "رجل", "ارجل", "قائمه", "فخذ", "ساق", "thigh", "shin", "calf"], &toks, &s) {
        if front { return pick(sfx(if lower { "leg_front_lower" } else { "leg_front" }), 0.9); }
        if back { return pick(sfx(if lower { "leg_back_lower" } else { "leg_back" }), 0.9); }
        if upper { return pick(sfx("leg_upper"), 0.9); }
        if lower { return pick(sfx("leg_lower"), 0.9); }
        return pick(sfx("leg"), 0.85);
    }
    if has(&["arm", "arms", "ذراع", "يد", "عضد", "ساعد", "forearm", "upperarm", "sleeve", "كم"], &toks, &s) {
        if upper { return pick(sfx("arm_upper"), 0.9); }
        if lower { return pick(sfx("arm_lower"), 0.9); }
        return pick(sfx("arm"), 0.85);
    }
    if has(&["bg", "background", "sky", "ground", "floor", "خلفيه", "سماء", "ارض", "scene"], &toks, &s) {
        return pick("background".into(), 0.9);
    }
    if has(&["pelvis", "hip", "hips", "حوض", "ورك"], &toks, &s) { return pick("pelvis".into(), 0.9); }
    if has(&["chest", "صدر"], &toks, &s) { return pick("chest".into(), 0.85); }
    if has(&["torso", "body", "trunk", "belly", "جسم", "جذع", "بطن", "بدن"], &toks, &s) { return pick("torso".into(), 0.9); }
    if has(&["spine", "عمود"], &toks, &s) { return pick("spine".into(), 0.8); }
    if has(&["shirt", "dress", "skirt", "coat", "pants", "قميص", "فستان", "تنوره", "معطف", "بنطلون", "ملابس"], &toks, &s) { return pick("clothing".into(), 0.75); }
    if has(&["hat", "cap", "glasses", "scarf", "bag", "sword", "قبعه", "نظاره", "وشاح", "حقيبه", "سيف", "اكسسوار"], &toks, &s) { return pick("accessory".into(), 0.75); }
    None
}

fn kind_from_names(doc: &Document) -> Option<(String, f32)> {
    let mut words = norm(&doc.name);
    for l in &doc.layers {
        words.push(' ');
        words.push_str(&norm(&l.name));
    }
    let table: [(&[&str], &str); 13] = [
        (&["dog", "puppy", "كلب", "جرو"], "dog"),
        (&["cat", "kitten", "قطه", "قط", "بزون"], "cat"),
        (&["bird", "chicken", "rooster", "eagle", "طير", "طائر", "ديك", "دجاجه", "نسر", "عصفور"], "bird"),
        (&["horse", "pony", "حصان", "مهر"], "horse"),
        (&["fish", "سمكه", "سمك"], "fish"),
        (&["snake", "serpent", "افعى", "ثعبان", "حيه"], "snake"),
        (&["dragon", "تنين"], "dragon"),
        (&["robot", "روبوت", "رجل الي"], "robot"),
        (&["monster", "وحش"], "monster"),
        (&["insect", "bug", "ant", "bee", "butterfly", "حشره", "نمله", "نحله", "فراشه"], "insect"),
        (&["fox", "wolf", "goat", "ox", "pig", "alpaca", "ثعلب", "ذئب", "ماعز", "ثور", "خنزير"], "quadruped"),
        (&["human", "man", "woman", "boy", "girl", "person", "انسان", "رجل", "امراه", "ولد", "بنت", "طفل"], "human"),
        (&["mouse", "فار"], "quadruped"),
    ];
    let toks: Vec<String> = words.split_whitespace().map(String::from).collect();
    for (keys, kind) in table {
        if keys.iter().any(|k| toks.iter().any(|t| t == k)) {
            return Some((kind.to_string(), 0.7));
        }
    }
    None
}

fn base(part: &str) -> &str {
    part.trim_end_matches("_l").trim_end_matches("_r")
}

/// تحليل الشخصية من الطبقات المرئية.
pub fn analyze(doc: &Document, only: Option<&[Id]>) -> Analysis {
    let mut notes = vec![];
    let layers: Vec<&Layer> = doc
        .layers
        .iter()
        .filter(|l| l.visible && only.map_or(true, |o| o.contains(&l.id)))
        .collect();
    let geoms: Vec<Option<PartGeom>> = layers.iter().map(|l| geometry(doc, l)).collect();
    let canvas_area = (doc.width * doc.height) as f32;
    let mut parts: Vec<PartGuess> = vec![];
    // 1) الاسم أو اختيار المستخدم أولاً
    for (l, g) in layers.iter().zip(&geoms) {
        if g.is_none() {
            continue;
        }
        if let Some(p) = &l.part {
            parts.push(PartGuess { layer: l.id, name: l.name.clone(), part: p.clone(), confidence: 1.0, source: "user".into(), alternatives: vec![] });
        } else if let Some((p, c)) = part_from_name(&l.name) {
            parts.push(PartGuess { layer: l.id, name: l.name.clone(), part: p, confidence: c, source: "name".into(), alternatives: vec![] });
        } else if g.as_ref().map_or(false, |g| g.area > canvas_area * 0.8) {
            parts.push(PartGuess { layer: l.id, name: l.name.clone(), part: "background".into(), confidence: 0.8, source: "shape".into(), alternatives: vec![] });
        }
    }
    let flat_image = layers.iter().filter(|l| geoms_of(&geoms, &layers, l.id).is_some()).count() <= 1;
    if flat_image {
        notes.push("الشخصية بطبقة وحدة: لازم تفصل الأجزاء (رأس، جسم، أطراف) بطبقات قبل الهيكل التلقائي، أو تضيف العظام يدوياً.".into());
    }
    // 2) الشكل للطبقات بدون اسم واضح
    let known: Vec<Id> = parts.iter().map(|p| p.layer).collect();
    let unknown: Vec<(&Layer, &PartGeom)> = layers
        .iter()
        .zip(&geoms)
        .filter_map(|(l, g)| g.as_ref().map(|g| (*l, g)))
        .filter(|(l, _)| !known.contains(&l.id))
        .collect();
    let character: Vec<&PartGeom> = layers
        .iter()
        .zip(&geoms)
        .filter_map(|(l, g)| g.as_ref().map(|g| (l, g)))
        .filter(|(l, _)| parts.iter().find(|p| p.layer == l.id).map_or(true, |p| p.part != "background"))
        .map(|(_, g)| g)
        .collect();
    if !unknown.is_empty() && !character.is_empty() {
        // الجسم: أكبر جزء مجهول قريب من مركز الشخصية، إلا إذا الجسم معروف بالاسم
        let body_known = parts.iter().find(|p| matches!(p.part.as_str(), "torso" | "chest" | "pelvis")).map(|p| p.layer);
        let body_geom: Option<PartGeom> = match body_known {
            Some(l) => geoms_of(&geoms, &layers, l).cloned(),
            None => unknown.iter().max_by(|a, b| a.1.area.partial_cmp(&b.1.area).unwrap()).map(|(_, g)| (*g).clone()),
        };
        if let Some(body) = body_geom {
            let horizontal = (body.bbox[2] - body.bbox[0]) > (body.bbox[3] - body.bbox[1]) * 1.25;
            let bw = body.bbox[2] - body.bbox[0];
            let bh = body.bbox[3] - body.bbox[1];
            // اتجاه الوجه (للأجسام الأفقية): الجهة التي فيها جزء مدمج أعلى من الجسم
            for (l, g) in &unknown {
                if g.layer == body.layer {
                    if body_known.is_none() {
                        parts.push(PartGuess { layer: l.id, name: l.name.clone(), part: "torso".into(), confidence: 0.6, source: "shape".into(), alternatives: vec![] });
                    }
                    continue;
                }
                let rel_x = (g.cx - body.cx) / bw.max(1.0);
                let rel_y = (g.cy - body.cy) / bh.max(1.0);
                let above = g.bbox[3] <= body.bbox[1] + bh * 0.35;
                let below = g.bbox[1] >= body.bbox[1] + bh * 0.55;
                let vertical_limb = g.elong > 1.6 && (g.axis.sin().abs() > 0.6);
                let small = g.area < body.area * 0.08 && g.elong < 2.5;
                let side = if g.cx < body.cx { 'r' } else { 'l' }; // يمين الشخصية = يسار الشاشة (مواجهة)
                let (part, conf, alts): (String, f32, Vec<String>) = if small {
                    // أجزاء الوجه: داخل منطقة الرأس — تُحدد لاحقاً بعد معرفة الرأس
                    ("face_detail".into(), 0.3, vec!["eye".into(), "mouth".into(), "accessory".into()])
                } else if below && vertical_limb {
                    ("leg".into(), 0.65, vec!["arm".into(), "tail".into()])
                } else if above && !vertical_limb && g.elong < 2.2 && g.area > body.area * 0.08 {
                    ("head".into(), 0.6, vec!["hair".into(), "wing".into()])
                } else if horizontal && (rel_x.abs() > 0.45) && rel_y < 0.2 && g.elong < 2.2 {
                    ("head".into(), 0.5, vec!["tail".into()])
                } else if horizontal && rel_x.abs() > 0.4 && g.elong >= 1.8 {
                    ("tail".into(), 0.55, vec!["leg".into(), "neck".into()])
                } else if !horizontal && rel_x.abs() > 0.35 && rel_y < 0.35 && g.elong >= 1.5 {
                    (format!("arm_{side}"), 0.6, vec!["wing".into(), "leg".into()])
                } else if g.area > body.area * 0.35 && rel_y < 0.1 && rel_x.abs() > 0.2 {
                    (format!("wing_{side}"), 0.45, vec![format!("arm_{side}")])
                } else if !horizontal && rel_x.abs() > 0.45 && rel_y > 0.2 && g.elong >= 1.6 {
                    ("tail".into(), 0.45, vec![format!("arm_{side}"), "leg".into()])
                } else {
                    ("unknown".into(), 0.2, vec!["accessory".into(), "clothing".into()])
                };
                parts.push(PartGuess { layer: l.id, name: l.name.clone(), part, confidence: conf, source: "shape".into(), alternatives: alts });
            }
            // الأرجل: ترتيب أمامي/خلفي ويمين/يسار حسب الموقع
            let face_dir = head_dir(&parts, &geoms, &layers, &body);
            let mut legs: Vec<usize> = parts.iter().enumerate().filter(|(_, p)| p.part == "leg").map(|(i, _)| i).collect();
            legs.sort_by(|a, b| {
                let ga = geoms_of(&geoms, &layers, parts[*a].layer).unwrap();
                let gb = geoms_of(&geoms, &layers, parts[*b].layer).unwrap();
                ga.cx.partial_cmp(&gb.cx).unwrap()
            });
            if legs.len() >= 3 {
                // رباعي: النصف القريب من الرأس أمامي
                for &i in &legs {
                    let g = geoms_of(&geoms, &layers, parts[i].layer).unwrap();
                    let front = (g.cx - body.cx) * face_dir >= 0.0;
                    let pos = if front { "leg_front" } else { "leg_back" };
                    parts[i].part = pos.into();
                }
                for pos in ["leg_front", "leg_back"] {
                    let mut grp: Vec<usize> = legs.iter().copied().filter(|&i| parts[i].part == pos).collect();
                    // الرجل الأبعد عن المشاهد غالباً مرسومة خلف (ترتيب طبقة أقل) = يسار للمواجهة الجانبية
                    grp.sort_by_key(|&i| doc.layer_index(parts[i].layer).unwrap_or(0));
                    for (k, &i) in grp.iter().enumerate() {
                        parts[i].part = format!("{pos}_{}", if k == 0 && grp.len() > 1 { 'l' } else { 'r' });
                        parts[i].confidence = 0.6;
                    }
                }
            } else {
                for &i in &legs {
                    let g = geoms_of(&geoms, &layers, parts[i].layer).unwrap();
                    parts[i].part = format!("leg_{}", if g.cx < body.cx { 'r' } else { 'l' });
                }
            }
            // تفاصيل الوجه داخل الرأس
            if let Some(head) = parts.iter().find(|p| p.part == "head").and_then(|p| geoms_of(&geoms, &layers, p.layer)).cloned() {
                for p in parts.iter_mut().filter(|p| p.part == "face_detail") {
                    let g = geoms_of(&geoms, &layers, p.layer).unwrap();
                    let inside = g.cx >= head.bbox[0] && g.cx <= head.bbox[2] && g.cy >= head.bbox[1] - (head.bbox[3] - head.bbox[1]) * 0.4 && g.cy <= head.bbox[3];
                    if !inside {
                        p.part = "accessory".into();
                        p.confidence = 0.3;
                        continue;
                    }
                    let hy = (g.cy - head.bbox[1]) / (head.bbox[3] - head.bbox[1]).max(1.0);
                    let hx = (g.cx - (head.bbox[0] + head.bbox[2]) * 0.5) / (head.bbox[2] - head.bbox[0]).max(1.0);
                    let wide = (g.bbox[2] - g.bbox[0]) > (g.bbox[3] - g.bbox[1]) * 1.6;
                    let (part, c) = if hy < 0.0 {
                        (format!("ear_{}", if hx < 0.0 { 'r' } else { 'l' }), 0.55)
                    } else if hy > 0.6 && wide {
                        ("mouth".to_string(), 0.55)
                    } else if hy < 0.65 {
                        (format!("eye_{}", if hx < 0.0 { 'r' } else { 'l' }), 0.55)
                    } else if hx.abs() > 0.4 {
                        ("beak".to_string(), 0.4)
                    } else {
                        ("nose".to_string(), 0.4)
                    };
                    p.part = part;
                    p.confidence = c;
                }
            }
            for p in parts.iter_mut().filter(|p| p.part == "face_detail") {
                p.part = "accessory".into();
            }
        }
    }
    // 3) نوع الشخصية من الأجزاء
    let count = |b: &str| parts.iter().filter(|p| base(&p.part) == b || p.part.starts_with(&format!("{b}_"))).count();
    let legs = parts.iter().filter(|p| p.part.starts_with("leg") || p.part.starts_with("paw")).count();
    let front_back = parts.iter().filter(|p| p.part.starts_with("leg_front") || p.part.starts_with("leg_back") || p.part.starts_with("paw_")).count();
    let arms = parts.iter().filter(|p| p.part.starts_with("arm") || p.part.starts_with("hand")).count();
    let wings = count("wing");
    let tail = count("tail");
    let beak = count("beak");
    let fins = count("fin");
    let horns = count("horn");
    let quad = front_back >= 3 || (legs >= 4 && arms == 0);
    let (shape_kind, shape_conf) = if wings >= 1 && quad {
        ("dragon", 0.7)
    } else if wings >= 1 && (beak >= 1 || legs <= 2) {
        ("bird", if beak >= 1 { 0.85 } else { 0.6 })
    } else if quad {
        (if horns > 0 { "monster" } else { "quadruped" }, 0.7)
    } else if arms >= 1 && legs >= 1 {
        ("human", 0.7)
    } else if legs == 0 && arms == 0 && (fins > 0) {
        ("fish", 0.7)
    } else if legs == 0 && arms == 0 && tail > 0 {
        ("snake", 0.45)
    } else if legs >= 6 {
        ("insect", 0.6)
    } else if parts.iter().any(|p| p.part == "head") {
        ("cartoon", 0.4)
    } else {
        ("object", 0.3)
    };
    let (mut kind, mut kind_conf) = (shape_kind.to_string(), shape_conf);
    if let Some((k, c)) = kind_from_names(doc) {
        // الاسم يدقق النوع إن كان متوافقاً مع البنية
        let compatible = match k.as_str() {
            "dog" | "cat" | "horse" | "quadruped" => quad || shape_kind == "cartoon",
            "bird" => wings > 0 || beak > 0 || shape_kind == "cartoon",
            "human" | "robot" => !quad,
            _ => true,
        };
        if compatible {
            kind = if k == "quadruped" && shape_kind == "human" { "cartoon".into() } else { k };
            kind_conf = (kind_conf + c).min(0.95);
        } else {
            notes.push(format!("الاسم يوحي بـ{k} لكن الأجزاء تشبه {shape_kind}؛ اعتمدت الأجزاء."));
        }
    }
    if let Some(user) = &doc.character {
        kind = user.clone();
        kind_conf = 1.0;
    }
    let ambiguous = parts.iter().filter(|p| p.confidence < 0.5 && p.part != "background").map(|p| p.layer).collect();
    Analysis { kind, kind_confidence: kind_conf, parts, ambiguous, notes, flat_image }
}

fn geoms_of<'a>(geoms: &'a [Option<PartGeom>], layers: &[&Layer], id: Id) -> Option<&'a PartGeom> {
    layers.iter().position(|l| l.id == id).and_then(|i| geoms[i].as_ref())
}

/// جهة الرأس بالنسبة للجسم على المحور الأفقي (+1 يمين الشاشة، -1 يسار).
fn head_dir(parts: &[PartGuess], geoms: &[Option<PartGeom>], layers: &[&Layer], body: &PartGeom) -> f32 {
    parts
        .iter()
        .find(|p| p.part == "head")
        .and_then(|p| geoms_of(geoms, layers, p.layer))
        .map_or(1.0, |h| if h.cx >= body.cx { 1.0 } else { -1.0 })
}
