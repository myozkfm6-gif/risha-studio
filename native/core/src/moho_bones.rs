//! تصدير مشروع ريشة لموهو بعظامه: هيكل حقيقي، الرسم مربوط بالعظام، حركة العظام مفاتيح،
//! عصي التحكم تصير عظام ذكية، والأقنعة أقنعة موهو.
//!
//! موهو ما عنده أوزان لكل نقطة، فكل نقطة تنربط بعظمتها الأقوى. الفرق (المفاصل الناعمة، لفة الراس،
//! تشويه الطبقة...) ينكتب مفاتيح تصحيح على النقاط بإطاراتها بس، حتى الحركة تطلع مثل ريشة.
use crate::anim::Local;
use crate::exchange::{keep_mask, key_frames, r5, Exported};
use crate::geom::Affine;
use crate::model::*;
use crate::{render, rig, stroke};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

/// فرق أقل من هذا (بكسل) ما ينكتب له مفتاح تصحيح.
const TOL: f32 = 0.35;
/// العظمة الثابتة (للرسم الي مو مربوط بعظمة).
const ANCHOR: &str = "ثابت";

fn blank() -> Value { serde_json::from_str(include_str!("moho_blank.json")).expect("قوالب موهو") }

fn uuid(n: u64) -> String { let h = n.wrapping_mul(0x9E37_79B9_7F4A_7C15); format!("{:08x}-{:04x}-4{:03x}-8{:03x}-{:012x}", h >> 32, (h >> 16) & 0xFFFF, h & 0xFFF, (h >> 40) & 0xFFF, n) }

/// يكتب مفاتيح قناة موهو (مع بقاء باقي حقول القالب).
fn set(ch: &mut Value, keys: Vec<(u32, Value)>) {
    let step = matches!(ch["type"].as_str(), Some("Bool") | Some("String") | Some("Int"));
    let it = json!({"im": if step { 3 } else { 0 }, "v1": -1.0, "v2": -1.0, "in": 1, "h": 0, "s": false, "t": 0});
    ch["interp"] = Value::Array(vec![it; keys.len()]);
    ch["when"] = Value::Array(keys.iter().map(|k| json!(k.0)).collect());
    ch["val"] = Value::Array(keys.into_iter().map(|k| k.1).collect());
}

/// قناة من قيمة الراحة وقيمة كل إطار (إطار ريشة f = إطار موهو f+1) بأقل مفاتيح.
fn animate(ch: &mut Value, rest: (f32, f32), frames: &[(f32, f32)], tol: f32, to: impl Fn((f32, f32)) -> Value) {
    let mut v = vec![rest];
    v.extend_from_slice(frames);
    let ks = key_frames(&v, tol);
    set(ch, ks.into_iter().map(|i| (i as u32, to(v[i]))).collect());
}

/// قناة بخطوة (تتغير فجأة): مفتاح بس وقت التغيّر.
fn steps(ch: &mut Value, rest: Value, frames: impl Iterator<Item = Value>) {
    let mut keys = vec![(0u32, rest)];
    for (f, v) in frames.enumerate() { if v != keys[keys.len() - 1].1 { keys.push((f as u32 + 1, v)); } }
    set(ch, keys);
}

/// يضيف حركة ذكية (action) لقناة: قيم عند خطوات العصا.
fn action(ch: &mut Value, name: &str, keys: Vec<(u32, Value)>) {
    let mut pose = ch.clone();
    if let Some(o) = pose.as_object_mut() { o.remove("actions"); }
    set(&mut pose, keys);
    let mut list = ch["actions"].as_array().cloned().unwrap_or_default();
    list.push(json!({"name": name, "pose": pose}));
    ch["actions"] = Value::Array(list);
}

/// الهيكل بترتيب موهو (الأب قبل الابن) ونسخة من المشروع تمثل شلون موهو راح يحسبه.
struct Rig {
    /// المشروع بعظام مرتبة وبخصائص موهو (الابن ما يرث تكبير أبوه).
    moho: Document,
    /// ترتيب موهو ← ترتيب ريشة.
    from: Vec<usize>,
    index: HashMap<Id, usize>,
}

impl Rig {
    fn new(doc: &Document) -> Rig {
        let n = doc.bones.len();
        let mut from: Vec<usize> = vec![];
        let mut seen = vec![false; n];
        fn add(doc: &Document, i: usize, seen: &mut [bool], out: &mut Vec<usize>, depth: usize) {
            if seen[i] { return; }
            seen[i] = true;
            if let Some(p) = doc.bones[i].parent.and_then(|p| doc.bone_index(p)) { if depth < 512 { add(doc, p, seen, out, depth + 1); } }
            out.push(i);
        }
        for i in 0..n { add(doc, i, &mut seen, &mut from, 0); }
        let mut moho = doc.clone();
        moho.smart_bones.clear();
        moho.controllers.clear();
        moho.fx.clear();
        moho.bones = from.iter().map(|&i| {
            let mut b = doc.bones[i].clone();
            b.solo_scale = true;
            b.sy = if b.sy < 0.0 { -1.0 } else { 1.0 };
            b
        }).collect();
        let index = moho.bones.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
        Rig { moho, from, index }
    }

    /// وضع ريشة (بترتيبها) ← وضع موهو.
    fn locals(&self, locals: &[Local]) -> Vec<Local> {
        self.from.iter().enumerate().map(|(k, &i)| { let mut l = locals[i]; l.sy = self.moho.bones[k].sy; l }).collect()
    }

    /// معكوس تشويه كل عظمة: من مكان النقطة المطلوب لمكانها بطبقة موهو.
    fn inverse(&self, locals: &[Local]) -> Vec<Affine> {
        let w = rig::world(&self.moho, &self.locals(locals));
        rig::skin_matrices(&self.moho, &w).iter().map(|m| m.invert().unwrap_or_default()).collect()
    }

    /// العظمة الأقوى لكل نقطة (رقم موهو)، أو None.
    fn bind(&self, layer: &Layer, s: &Stroke) -> Vec<Option<usize>> {
        let whole = layer.bone.or_else(|| layer.parents.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0)).and_then(|b| self.index.get(&b).copied());
        match &s.skin {
            Some(w) if w.len() == s.points.len() => w.iter().map(|w| w.pairs().into_iter().filter(|p| p.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).and_then(|p| self.index.get(&p.0).copied()).or(whole)).collect(),
            _ => vec![whole; s.points.len()],
        }
    }
}

/// خط واحد جاهز للكتابة.
struct Line {
    stroke: Stroke,
    fill: bool,
    outline: bool,
    bone: Vec<usize>,
    /// مكان كل نقطة بطبقة موهو: [الراحة ثم كل إطار].
    at: Vec<Vec<(f32, f32)>>,
    widths: Vec<f32>,
    /// حالات عصي التحكم: (اسم الحركة، لكل خطوة مكان كل نقطة).
    dials: Vec<(usize, Vec<Vec<(f32, f32)>>)>,
}

/// طبقة رسم من ريشة (أو خلية من خلاياها).
struct Part { li: usize, name: String, cell: Option<u32>, lines: Vec<Line>, fills_only: bool, strokes_from: usize, raw: Option<usize> }

/// `steps`: (إطار الحركة، قيمة العصا 0..1). `span`: زاوية عظمة التحكم عند آخر خطوة (راديان).
struct Dial { name: String, ci: usize, axis: usize, sign: f32, steps: Vec<(u32, f32)>, span: f64, driver: Option<usize> }

impl Dial {
    fn action(&self) -> String { format!("{}{}", self.name, if self.sign < 0.0 { " 2" } else { "" }) }

    /// عظمة ذكية مفتاحها على الخط الزمني: موهو راح يضيف أثر حركتها فوگ المفاتيح، فنرجع الحالتين حوالي
    /// زاوية العظمة ونسبة المزج. `None` = هالحركة ما تشتغل بهالزاوية.
    fn at(&self, delta: f32) -> Option<(usize, usize, f32)> {
        let d = delta * self.sign;
        if self.driver.is_none() || d <= 1e-4 { return None; }
        let k = self.steps.iter().rposition(|x| x.1 <= d).unwrap_or(0);
        let k2 = (k + 1).min(self.steps.len() - 1);
        let u = if k2 == k { 0.0 } else { ((d - self.steps[k].1) / (self.steps[k2].1 - self.steps[k].1)).clamp(0.0, 1.0) };
        Some((k, k2, u))
    }
}

pub fn export(src: &Document, progress: impl FnMut(f32)) -> Result<Exported, String> { export_with(src, true, progress) }

/// `need_bones` = false: مشروع بدون عظام ينكتب بنفس قوالب موهو (كل شي على عظمة «ثابت»).
pub fn export_with(src: &Document, need_bones: bool, progress: impl FnMut(f32)) -> Result<Exported, String> { export_dials(src, need_bones, true, progress) }

/// `use_dials` = false: عصي التحكم والعظام الذكية ما تنبني، ونتيجتها تنخبز بمفاتيح العظام والنقاط (لإضافة Lua).
pub fn export_dials(src: &Document, need_bones: bool, use_dials: bool, mut progress: impl FnMut(f32)) -> Result<Exported, String> {
    let flat = crate::facing::baked(src);
    let doc = flat.as_ref().unwrap_or(src);
    if need_bones && doc.bones.is_empty() { return Err("المشروع ما بي عظام. اختر «رسم جاهز بدون عظام».".into()); }
    // الشخصية المقصوصة من صور PNG: صورها ما تنكتب بملف موهو، فما نطلع ملف ناقص ونسكت
    let images = src.layers.iter().filter(|l| l.visible && l.image.is_some()).count();
    let drawn = src.layers.iter().filter(|l| l.visible && l.image.is_none() && l.cells.iter().any(|c| !c.strokes.is_empty())).count();
    if images > drawn { return Err("هاي الشخصية معمولة من صور (PNG) مو رسم بالمحرك، وصورها ما تنتقل لموهو بالعظام.".into()); }
    let t = blank();
    let n = doc.frames.max(1);
    let anchor = doc.bones.len();
    let rigd = Rig::new(doc);
    let (w, h) = (doc.width as f32, doc.height as f32);
    let k = h / 2.0;
    let px = |p: (f32, f32)| json!({"x": r5((p.0 - w / 2.0) / k), "y": r5((h / 2.0 - p.1) / k)});

    // وضع كل إطار، ومعكوس تشويه موهو بيه
    let ctxs: Vec<render::FrameCtx> = (0..n).map(|f| render::frame_ctx(doc, f as f32)).collect();
    let inv: Vec<Vec<Affine>> = ctxs.iter().map(|c| rigd.inverse(&c.pose.locals)).collect();
    progress(0.25);

    // حالات عصي التحكم: كل عصا لوحدها بدون مفاتيح
    let mut still = doc.clone();
    still.tracks.clear();
    still.strips.clear();
    for c in still.controllers.iter_mut() { c.value = [0.0, 0.0]; }
    let used = |ci: usize, axis: usize| { let c = &doc.controllers[ci]; c.bindings.iter().any(|b| match b.axis { Axis::X => axis == 0, Axis::Y => axis == 1, _ => true }) || c.actions.iter().any(|a| a.at[axis].abs() > 1e-3) };
    let mut dials = vec![];
    let mut taken: BTreeMap<String, u32> = Default::default();
    for b in &doc.bones { taken.insert(b.name.clone(), 1); }
    for (ci, c) in doc.controllers.iter().enumerate() {
        // عصا الاتجاهات (360): نص دورة بكل جهة، بخطوات دقيقة حتى تبديل الرسمة يصير بمكانه
        let turns = doc.view_sets.iter().any(|v| v.controller == Some(c.id));
        let used = |ci: usize, axis: usize| used(ci, axis) || (turns && axis == 0);
        let both = used(ci, 0) && used(ci, 1);
        for axis in 0..2 {
            if !used(ci, axis) { continue; }
            let mut name = if both { format!("{} {}", c.name, ["أفقي", "عمودي"][axis]) } else { c.name.clone() };
            while taken.contains_key(&name) { name.push('·'); }
            taken.insert(name.clone(), 1);
            let (count, gap, span) = if turns && axis == 0 { (16u32, 3u32, std::f64::consts::PI) } else { (2, 12, 1.0) };
            let steps: Vec<(u32, f32)> = (0..=count).map(|i| (i * gap, i as f32 / count as f32)).collect();
            for sign in [1.0, -1.0] { dials.push(Dial { name: name.clone(), ci, axis, sign, steps: steps.clone(), span, driver: None }); }
        }
    }
    // العظام الذكية بريشة: حركة موهو باسم العظمة نفسها، وجهة لكل اتجاه دوران
    let mut drivers: Vec<usize> = doc.smart_bones.iter().filter_map(|s| doc.bone_index(s.bone)).collect();
    drivers.sort_unstable();
    drivers.dedup();
    let mut renamed: HashMap<usize, String> = HashMap::new();
    for bi in drivers {
        let id = doc.bones[bi].id;
        let rest = doc.bones[bi].rot;
        let angles: Vec<f32> = doc.smart_bones.iter().filter(|s| s.bone == id).flat_map(|s| s.curve.iter().map(|c| c[0] - rest)).collect();
        let mut name = doc.bones[bi].name.clone();
        if doc.bones.iter().filter(|b| b.name == name).count() > 1 || dials.iter().any(|d| d.name == name) { name = format!("{name}·{}", renamed.len() + 1); renamed.insert(bi, name.clone()); }
        for sign in [1.0f32, -1.0] {
            let far = angles.iter().map(|a| a * sign).fold(0.0, f32::max);
            if far < 0.01 { continue; }
            let steps: Vec<(u32, f32)> = (0..=12u32).map(|i| (i * 2, far * i as f32 / 12.0)).collect();
            dials.push(Dial { name: name.clone(), ci: 0, axis: 0, sign, steps, span: far as f64, driver: Some(bi) });
        }
    }
    if !use_dials { dials.clear(); }
    let posed: Vec<Vec<render::FrameCtx>> = dials.iter().map(|d| d.steps.iter().map(|&(_, v)| {
        let mut s = still.clone();
        match d.driver {
            None => s.controllers[d.ci].value[d.axis] = v * d.sign,
            Some(bi) => {
                let b = &doc.bones[bi];
                s.controllers.clear();
                s.smart_bones.retain(|x| x.bone == b.id);
                s.tracks = vec![Track { target: Target::Bone(b.id), channel: Channel::Rot, keys: vec![Key { frame: 0.0, value: b.rot + v * d.sign, interp: Interp::Linear }] }];
            }
        }
        render::frame_ctx(&s, 0.0)
    }).collect()).collect();
    let dial_inv: Vec<Vec<Vec<Affine>>> = posed.iter().map(|p| p.iter().map(|c| rigd.inverse(&c.pose.locals)).collect()).collect();
    progress(0.35);

    // جمع خطوط الطبقات: كل خلية رسم لحالها
    let mut parts: Vec<Part> = vec![];
    let (mut gradients, mut shades, mut images, mut effects) = (false, false, false, false);
    for (li, layer) in doc.layers.iter().enumerate() {
        if layer.kind != LayerKind::Draw { images = true; continue; }
        if !layer.effects.is_empty() { effects = true; }
        // رقعة المفصل: تعبئة الطبقة الهدف مقصوصة على شكل الرقعة
        let patch = layer.plus.as_deref().filter(|p| p.patch != 0 && p.patch != layer.id).and_then(|p| doc.layer_index(p.patch));
        let from = patch.unwrap_or(li);
        let source = render::cell_source(doc, &doc.layers[from]);
        let mut cells: Vec<u32> = source.cells.iter().map(|c| c.frame).collect();
        cells.sort_unstable();
        if patch.is_some() { parts.push(Part { li, name: format!("{} (رقعة)", layer.name), cell: None, lines: vec![], fills_only: false, strokes_from: li, raw: None }); }
        for (ci, &cf) in cells.iter().enumerate() {
            let cell = (cells.len() > 1).then_some(cf);
            let name = if cells.len() > 1 { format!("{} {}", layer.name, ci + 1) } else { layer.name.clone() };
            parts.push(Part { li, name, cell, lines: vec![], fills_only: patch.is_some(), strokes_from: from, raw: None });
        }
    }
    let mut raws: Vec<String> = vec![];
    let mesh_of = |part: &Part| -> String {
        let mut m = t["mesh"].clone();
        let (mut points, mut curves, mut shapes) = (vec![], vec![], vec![]);
        for line in &part.lines {
            let s = &line.stroke;
            let len = s.points.len();
            // نشيل النقاط الزايدة، بس تبقى الي تلزم بأي إطار أو الي تتبدل بيها العظمة
            let mut keep = vec![false; len];
            let mut states: Vec<&Vec<(f32, f32)>> = line.at.iter().collect();
            states.extend(line.dials.iter().flat_map(|d| d.1.iter()));
            for v in states {
                match keep_mask(v, TOL) { Some(m) => keep.iter_mut().zip(m).for_each(|(k, m)| *k |= m), None => keep.fill(true) }
                if keep.iter().all(|k| *k) { break; }
            }
            for j in 0..len {
                if j == 0 || j + 1 == len || line.bone[j] != line.bone[j - 1] || line.bone[j] != line.bone[j + 1] || (line.widths[j] - line.widths[j - 1]).abs() > 0.08 { keep[j] = true; }
            }
            let idx: Vec<usize> = (0..len).filter(|&j| keep[j]).collect();
            let start = points.len();
            let curve = curves.len();
            for &j in &idx {
                let mut p = t["point"].clone();
                p["parent"] = json!(line.bone[j]);
                let v: Vec<(f32, f32)> = line.at.iter().map(|f| f[j]).collect();
                animate(&mut p["position"], v[0], &v[1..], TOL, |q| px(q));
                for (di, states) in &line.dials {
                    if states.iter().all(|s| s[j] == line.at[0][j]) { continue; }
                    action(&mut p["position"], &dials[*di].action(), dials[*di].steps.iter().zip(states).map(|(&(f, _), s)| (f, px(s[j]))).collect());
                }
                set(&mut p["width"], vec![(0, json!(r5(line.widths[j])))]);
                p["curves"] = json!([{"curve": curve, "curve_points": points.len() - start}]);
                points.push(p);
            }
            let cnt = idx.len();
            // التعبئة تحتاج منحني مغلق؛ الخط المفتوح المعبّى نخفي قطعة الإغلاق من الخط
            let closed = s.closed || line.fill;
            let segs = if closed { cnt } else { cnt - 1 };
            let pts: Vec<Value> = (0..cnt).map(|i| {
                let mut cp = t["curve_point"].clone();
                cp["point"] = json!(start + i);
                cp["segments_on"] = json!(true);
                set(&mut cp["smoothness"], vec![(0, json!(0.0))]);
                cp
            }).collect();
            let mut c = t["curve"].clone();
            c["num_points"] = json!(cnt);
            c["closed"] = json!(closed);
            c["points"] = Value::Array(pts);
            set(&mut c["start_percent"], vec![(0, json!(0.0))]);
            set(&mut c["end_percent"], vec![(0, json!(1.0))]);
            curves.push(c);
            let mut shape = |fill: bool, outline: bool, segments: usize| {
                let mut sh = t["shape"].clone();
                sh["id"] = json!(shapes.len());
                sh["name"] = json!(format!("S{}", shapes.len() + 1));
                sh["has_fill"] = json!(fill);
                sh["has_outline"] = json!(outline);
                sh["edges"] = json!({"curve": vec![curve; segments], "segment": (0..segments).collect::<Vec<_>>(), "flag": vec![0; segments]});
                let col = |c: u32, a: f32| json!({"r": r5(((c >> 16) & 255) as f32 / 255.0), "g": r5(((c >> 8) & 255) as f32 / 255.0), "b": r5((c & 255) as f32 / 255.0), "a": r5(((c >> 24) as f32 / 255.0 * a).clamp(0.0, 1.0))});
                set(&mut sh["style"]["fill_color"], vec![(0, col(s.fill.unwrap_or(0), s.opacity))]);
                set(&mut sh["style"]["line_color"], vec![(0, col(s.color, s.opacity))]);
                sh["style"]["line_width"] = json!(r5(s.width / h));
                sh["style"]["line_caps"] = json!(if s.flat_caps { 0 } else { 1 });
                sh["style"]["uuid"] = json!(uuid(((part.li as u64) << 32) | (shapes.len() as u64 + 1) << 8 | part.cell.unwrap_or(0) as u64 & 255));
                shapes.push(sh);
            };
            if line.fill && line.outline && closed == s.closed { shape(true, true, segs); }
            else {
                if line.fill { shape(true, false, segs); }
                if line.outline { shape(false, true, if s.closed { cnt } else { cnt - 1 }); }
            }
        }
        let mut order = t["shape_order"].clone();
        set(&mut order, vec![(0, json!((0..shapes.len()).map(|i| i.to_string()).collect::<Vec<_>>().join("|")))]);
        m["next_shape_id"] = json!(shapes.len());
        m["anim_shape_order"] = json!(false);
        m["shape_order"] = order;
        m["points"] = Value::Array(points);
        m["curves"] = Value::Array(curves);
        m["shapes"] = Value::Array(shapes);
        m["groups"] = json!([]);
        m.to_string()
    };

    let total = parts.len().max(1);
    let mut anchored = false;
    for (pi, part) in parts.iter_mut().enumerate() {
        let from = part.strokes_from;
        let layer = &doc.layers[from];
        let source = render::cell_source(doc, layer);
        let fi = part.cell.unwrap_or_else(|| source.cells.iter().map(|c| c.frame).min().unwrap_or(0));
        let Some(cell) = Document::cell_index_at(source, fi) else { continue };
        let base = &source.cells[cell].strokes;
        // الإطارات الي هالخلية ظاهرة بيها
        let shown: Vec<bool> = (0..n).map(|f| Document::cell_index_at(source, f) == Some(cell)).collect();
        let per: Vec<Option<Vec<Vec<(f32, f32)>>>> = (0..n as usize).map(|f| shown[f].then(|| render::final_strokes(doc, &ctxs[f], from, f as u32).into_iter().map(|x| x.1).collect())).collect();
        // ألوان ونمط الخط من أول إطار ظاهر
        let first = (0..n as usize).find(|&f| shown[f]).map(|f| render::final_strokes(doc, &ctxs[f], from, f as u32)).unwrap_or_default();
        let dial_per: Vec<Vec<Vec<Vec<(f32, f32)>>>> = posed.iter().map(|p| p.iter().map(|c| render::final_strokes(&still, c, from, fi).into_iter().map(|x| x.1).collect()).collect()).collect();
        for (si, raw) in base.iter().enumerate() {
            let s = first.get(si).and_then(|x| x.0.clone()).unwrap_or_else(|| raw.clone());
            let len = s.points.len();
            if len < 2 { continue; }
            let fill = s.fill.map_or(false, |c| c >> 24 > 0) && len >= 3;
            let outline = !part.fills_only && s.width > 0.05 && s.color >> 24 > 0 && s.opacity > 0.0;
            if !fill && !outline { continue; }
            if s.gradient.is_some() { gradients = true; }
            if s.shade.is_some() { shades = true; }
            let bone: Vec<usize> = rigd.bind(layer, &s).into_iter().map(|b| b.unwrap_or(anchor)).collect();
            anchored |= bone.iter().any(|&b| b == anchor);
            let back = |m: &[Affine], j: usize, q: (f32, f32)| m.get(bone[j]).map_or(q, |m| m.apply(q.0, q.1));
            let rest: Vec<(f32, f32)> = s.points.iter().map(|p| (p.x, p.y)).collect();
            let mut at = vec![rest.clone()];
            for f in 0..n as usize {
                let prev = at[f].clone();
                at.push(match per[f].as_ref().and_then(|v| v.get(si)).filter(|x| x.len() == len) {
                    Some(x) => x.iter().enumerate().map(|(j, &q)| { let p = back(&inv[f], j, q); if (p.0 - rest[j].0).hypot(p.1 - rest[j].1) <= TOL { rest[j] } else { p } }).collect(),
                    // الخلية مخفية بهالإطار: تبقى على آخر وضع (أو الراحة)
                    None => if f == 0 { rest.clone() } else { prev },
                });
            }
            let dials_at: Vec<(usize, Vec<Vec<(f32, f32)>>)> = dials.iter().enumerate().filter_map(|(d, _)| {
                let states: Vec<Vec<(f32, f32)>> = dial_per[d].iter().enumerate().map(|(step, v)| match v.get(si).filter(|x| x.len() == len) {
                    Some(x) => x.iter().enumerate().map(|(j, &q)| { let p = back(&dial_inv[d][step], j, q); if (p.0 - rest[j].0).hypot(p.1 - rest[j].1) <= TOL { rest[j] } else { p } }).collect(),
                    None => rest.clone(),
                }).collect();
                states.iter().any(|v| v != &rest).then(|| (d, states))
            }).collect();
            for (d, states) in &dials_at {
                let dial: &Dial = &dials[*d];
                let Some(bi) = dial.driver else { continue };
                for f in 0..n as usize {
                    let Some((a, b, u)) = dial.at(ctxs[f].pose.locals[bi].rot - doc.bones[bi].rot) else { continue };
                    if !shown[f] { continue; }
                    for j in 0..len {
                        let off = |k: usize| (states[k][j].0 - rest[j].0, states[k][j].1 - rest[j].1);
                        let (x, y) = (off(a), off(b));
                        at[f + 1][j].0 -= x.0 + (y.0 - x.0) * u;
                        at[f + 1][j].1 -= x.1 + (y.1 - x.1) * u;
                    }
                }
            }
            let widths = s.points.iter().map(|p| if s.width > 0.05 { stroke::point_width(s.brush, s.width, p.p) / s.width } else { 1.0 }).collect();
            part.lines.push(Line { stroke: s, fill, outline, bone, at, widths, dials: dials_at });
        }
        if !part.lines.is_empty() {
            part.raw = Some(raws.len());
            raws.push(mesh_of(part));
            part.lines = vec![];
        }
        progress(0.35 + 0.5 * (pi + 1) as f32 / total as f32);
    }

    let mut ids = 1u64;
    let mut next = || { ids += 1; uuid(ids) };

    // الهيكل: العظام + العظمة الثابتة + عظام العصي
    let world = rig::world(&rigd.moho, &rig::rest_locals(&rigd.moho));
    let mut bones = vec![];
    let flags = crate::moho_extras::bone_flags(doc);
    for (i, b) in rigd.moho.bones.iter().enumerate() {
        let src_i = rigd.from[i];
        let mut o = t["bone"].clone();
        let parent = b.parent.and_then(|p| rigd.index.get(&p).copied());
        o["name"] = json!(renamed.get(&src_i).unwrap_or(&b.name));
        o["parent"] = json!(parent.map_or(-1, |p| p as i64));
        o["length"] = json!(r5(b.length / k));
        o["hidden"] = json!(b.hidden);
        o["fixed_angle"] = json!(b.fixed_angle);
        if let Some(id) = doc.bones.get(src_i).map(|b| b.id) {
            if flags.shy.contains(&id) { o["shy"] = json!(true); }
            if flags.no_ik.contains(&id) { o["ignored_by_ik"] = json!(true); }
        }
        if b.squash > 0.0 { o["scaling_mode"] = json!(2); o["squash_stretch_scaling"] = json!(r5(b.squash)); }
        if let Some(l) = b.limit {
            o["constraints"] = json!(true);
            o["min_constraint"] = json!(r5(b.rot - l[1]));
            o["max_constraint"] = json!(r5(b.rot - l[0]));
        }
        let root = parent.is_none();
        // الجذر بإحداثيات المشهد، والأبناء نسبة للأب؛ y بموهو لفوگ والزاوية عكس ريشة
        let pos = |x: f32, y: f32| if root { px((x, y)) } else { json!({"x": r5(x / k), "y": r5(-y / k)}) };
        let mut l: Vec<Local> = ctxs.iter().map(|c| c.pose.locals[src_i]).collect();
        for (d, dial) in dials.iter().enumerate() {
            let Some(bi) = dial.driver.filter(|&bi| bi != src_i) else { continue };
            for (f, v) in l.iter_mut().enumerate() {
                let Some((a, z, u)) = dial.at(ctxs[f].pose.locals[bi].rot - doc.bones[bi].rot) else { continue };
                let r = posed[d][0].pose.locals[src_i];
                let (p, q) = (posed[d][a].pose.locals[src_i], posed[d][z].pose.locals[src_i]);
                let mix = |p: f32, q: f32, r: f32| p + (q - p) * u - r;
                v.x -= mix(p.x, q.x, r.x); v.y -= mix(p.y, q.y, r.y); v.rot -= mix(p.rot, q.rot, r.rot); v.sx -= mix(p.sx, q.sx, r.sx);
            }
        }
        animate(&mut o["anim_pos"], (b.x, b.y), &l.iter().map(|l| (l.x, l.y)).collect::<Vec<_>>(), 0.1, |v| pos(v.0, v.1));
        animate(&mut o["anim_angle"], (b.rot, 0.0), &l.iter().map(|l| (l.rot, 0.0)).collect::<Vec<_>>(), 0.001, |v| json!(r5(-v.0)));
        animate(&mut o["anim_scale"], (b.sx.abs(), 0.0), &l.iter().map(|l| (l.sx.abs(), 0.0)).collect::<Vec<_>>(), 0.001, |v| json!(r5(v.0)));
        steps(&mut o["flip_h"], json!(b.sx < 0.0), l.iter().map(|l| json!(l.sx < 0.0)));
        steps(&mut o["flip_v"], json!(b.sy < 0.0), l.iter().map(|_| json!(b.sy < 0.0)));
        // حركة هالعظمة بكل عصا
        for (d, dial) in dials.iter().enumerate() {
            let s: Vec<Local> = posed[d].iter().map(|c| c.pose.locals[src_i]).collect();
            // العظمة الذكية نفسها: زاويتها هي الي تمشي الحركة
            if dial.driver == Some(src_i) {
                action(&mut o["anim_angle"], &dial.action(), dial.steps.iter().map(|&(f, v)| (f, json!(r5(-(b.rot + v * dial.sign))))).collect());
                continue;
            }
            let r = s[0];
            let name = dial.action();
            if s.iter().any(|x| (x.rot - r.rot).abs() > 1e-3) { action(&mut o["anim_angle"], &name, dial.steps.iter().zip(&s).map(|(&(f, _), x)| (f, json!(r5(-(b.rot + x.rot - r.rot))))).collect()); }
            if s.iter().any(|x| (x.x - r.x).hypot(x.y - r.y) > 0.1) { action(&mut o["anim_pos"], &name, dial.steps.iter().zip(&s).map(|(&(f, _), x)| (f, pos(b.x + x.x - r.x, b.y + x.y - r.y))).collect()); }
            if s.iter().any(|x| (x.sx - r.sx).abs() > 1e-3) { action(&mut o["anim_scale"], &name, dial.steps.iter().zip(&s).map(|(&(f, _), x)| (f, json!(r5(b.sx.abs() + x.sx.abs() - r.sx.abs())))).collect()); }
        }
        bones.push(o);
    }
    let lowest = world.iter().map(|m| m.tx).fold(w / 2.0, f32::min);
    let mut anchor_bone = t["bone"].clone();
    anchor_bone["name"] = json!(ANCHOR);
    anchor_bone["length"] = json!(r5(h * 0.04 / k));
    set(&mut anchor_bone["anim_pos"], vec![(0, px((w / 2.0, h / 2.0)))]);
    anchor_bone["hidden"] = json!(true);
    // بس إذا أكو رسم مو مربوط بعظمة (عظام التحكم بعدها ما يشير إلها أحد برقمها)
    if anchored { bones.push(anchor_bone); }
    // عظام العصي: وحدة لكل محور، مصفوفة على يسار الشخصية
    let mut seen: Vec<&str> = vec![];
    for d in &dials {
        if d.driver.is_some() || d.sign < 0.0 || seen.contains(&d.name.as_str()) { continue; }
        seen.push(&d.name);
        let mut o = t["bone"].clone();
        o["name"] = json!(d.name);
        o["length"] = json!(r5(h * 0.06 / k));
        o["constraints"] = json!(true);
        o["min_constraint"] = json!(r5(-d.span as f32));
        o["max_constraint"] = json!(r5(d.span as f32));
        set(&mut o["anim_pos"], vec![(0, px(((lowest - h * 0.12).max(h * 0.03), h * 0.08 + seen.len() as f32 * h * 0.07)))]);
        // زاوية العصا (±1 راديان) تختار الخطوة: 24 = آخر العصا
        let last = d.steps.last().map_or(24, |s| s.0);
        for (nm, sign) in [(d.name.clone(), 1.0f64), (format!("{} 2", d.name), -1.0)] { action(&mut o["anim_angle"], &nm, vec![(0, json!(0.0)), (last, json!((sign * d.span * 1e5).round() / 1e5))]); }
        bones.push(o);
    }
    let mut actions: Vec<String> = vec![];
    for d in &dials { let nm = d.action(); if !actions.contains(&nm) { actions.push(nm); } }

    // الطبقات
    let mesh = |part: &Part, name: &str, uid: String| -> Value {
        let mut l = t["mesh_layer"].clone();
        l["name"] = json!(name);
        l["uuid"] = json!(uid);
        l["mesh"] = json!(format!("@@R{}@@", part.raw.unwrap_or(0)));
        l
    };
    let alpha_of = |li: usize| -> Vec<f32> { ctxs.iter().map(|c| c.pose.layer_opacity[li].clamp(0.0, 1.0)).collect() };
    // طبقة ريشة ← طبقة موهو (أو تبديل لخلاياها)، مع الظهور والشفافية
    let node = |li: usize, uid: &mut dyn FnMut() -> String| -> Option<Value> {
        let layer = &doc.layers[li];
        let own: Vec<&Part> = parts.iter().filter(|p| p.li == li && p.raw.is_some() && (layer.plus.as_deref().map_or(true, |x| x.patch == 0) || p.fills_only)).collect();
        if own.is_empty() { return None; }
        let mut l = if own.len() == 1 {
            mesh(own[0], &layer.name, uid())
        } else {
            let mut sw = t["switch_layer"].clone();
            sw["name"] = json!(layer.name);
            sw["uuid"] = json!(uid());
            sw["frame_by_frame"] = json!(false);
            sw["skeleton"] = t["skeleton"].clone();
            sw["switch_data"] = t["switch_extra"]["switch_data"].clone();
            let source = render::cell_source(doc, layer);
            // رسمة بإطار تعيد نفس الرسمات (رفرفة جناح، مشي): كل رسمة طبقة وحدة بس، والمفاتيح ترجع لها
            let mut kids: Vec<Value> = vec![];
            let mut seen: HashMap<String, String> = HashMap::new();
            let mut names: Vec<(Option<u32>, String)> = vec![];
            for p in &own {
                let name = format!("{} {}", layer.name, kids.len() + 1);
                let m = mesh(p, &name, uid());
                // نص الرسمة مخزون بـraws، فنقارنه هو ويا إعدادات الطبقة (بدون الاسم والمعرفات)
                let mut look = m.clone();
                if let Some(o) = look.as_object_mut() { o.remove("name"); }
                look["mesh"] = p.raw.and_then(|i| serde_json::from_str(&raws[i]).ok()).unwrap_or(Value::Null);
                let same = seen.entry(drawing_key(&look)).or_insert_with(|| { kids.push(m); name.clone() }).clone();
                names.push((p.cell, same));
            }
            let at = |f: u32| -> String { let c = Document::cell_index_at(source, f).map(|i| source.cells[i].frame); names.iter().find(|p| p.0 == c).unwrap_or(&names[0]).1.clone() };
            let mut ch = t["shape_order"].clone();
            steps(&mut ch, json!(at(0)), (0..n).map(|f| json!(at(f))));
            sw["switch_keys"] = ch;
            sw["layers"] = Value::Array(kids);
            sw
        };
        let mut a = alpha_of(li);
        for (d, dial) in dials.iter().enumerate() {
            let Some(bi) = dial.driver else { continue };
            for (f, v) in a.iter_mut().enumerate() {
                let Some((x, y, u)) = dial.at(ctxs[f].pose.locals[bi].rot - doc.bones[bi].rot) else { continue };
                let o = |k: usize| posed[d][k].pose.layer_opacity[li];
                *v = (*v - (o(x) + (o(y) - o(x)) * u - o(0))).clamp(0.0, 1.0);
            }
        }
        animate(&mut l["layer_effects"]["alpha"], (a[0], 0.0), &a.iter().map(|&a| (a, 0.0)).collect::<Vec<_>>(), 0.005, |v| json!(r5(v.0)));
        for (d, dial) in dials.iter().enumerate() {
            let o: Vec<f32> = posed[d].iter().map(|c| c.pose.layer_opacity[li].clamp(0.0, 1.0)).collect();
            if o.iter().any(|x| (x - o[0]).abs() > 0.005) {
                action(&mut l["layer_effects"]["alpha"], &dial.action(), dial.steps.iter().zip(&o).map(|(&(f, _), &x)| (f, json!(r5(x)))).collect());
            }
        }
        l["visible"] = json!(layer.visible);
        Some(l)
    };
    // الرقع: خطوط الرقعة نفسها هي القناع
    let patch_mask = |li: usize, uid: String| -> Option<Value> {
        let layer = &doc.layers[li];
        layer.plus.as_deref().filter(|p| p.patch != 0 && p.patch != layer.id)?;
        parts.iter().find(|p| p.li == li && !p.fills_only && p.raw.is_some()).map(|p| mesh(p, &p.name, uid))
    };

    // الأقنعة: الطبقات المتتالية الي بنفس القناع تنجمع بمجموعة (مثل موهو)
    type Mask = (Option<Id>, bool, Vec<Id>, Vec<Id>);
    let key = |l: &Layer| -> Mask { (l.clip, l.clip_invert, l.clip_add.clone(), l.clip_sub.clone()) };
    let mut top: Vec<Value> = vec![];
    let mut top_of: HashMap<usize, usize> = HashMap::new();
    let mut i = 0;
    while i < doc.layers.len() {
        let layer = &doc.layers[i];
        if let Some(mask) = patch_mask(i, next()) {
            if let Some(content) = node(i, &mut next) {
                let mut g = group(&t, &layer.name, next(), 2);
                let mut mask = mask;
                mask["masking"] = json!(4);
                let mut content = content;
                content["masking"] = json!(0);
                g["layers"] = Value::Array(vec![mask, content]);
                top_of.insert(i, top.len());
                top.push(g);
            }
            i += 1;
            continue;
        }
        if layer.clip.and_then(|c| doc.layer_index(c)).is_none() {
            if let Some(v) = node(i, &mut next) { top_of.insert(i, top.len()); top.push(v); }
            i += 1;
            continue;
        }
        let m = key(layer);
        let mut j = i;
        while j < doc.layers.len() && key(&doc.layers[j]) == m { j += 1; }
        let mut g = group(&t, &format!("{} (قناع)", layer.name), next(), if layer.clip_invert { 1 } else { 2 });
        let mut kids = vec![];
        let adds = m.0.into_iter().chain(m.2.iter().copied()).map(|id| (id, if layer.clip_invert { 5 } else { 4 }));
        for (id, mode) in adds.chain(m.3.iter().map(|&id| (id, 5))) {
            let Some(mi) = doc.layer_index(id) else { continue };
            if let Some(mut v) = node(mi, &mut next) {
                v["masking"] = json!(mode);
                v["visible"] = json!(true);
                v["name"] = json!(format!("{} (قص)", doc.layers[mi].name));
                kids.push(v);
            }
        }
        for li in i..j {
            if let Some(mut v) = node(li, &mut next) { v["masking"] = json!(0); top_of.insert(li, top.len()); kids.push(v); }
        }
        g["layers"] = Value::Array(kids);
        top.push(g);
        i = j;
    }
    progress(0.9);
    if top.is_empty() { return Err("ماكو رسم فكتور ينتقل.".into()); }

    let mut bl = t["bone_layer"].clone();
    bl["name"] = json!(if doc.name.is_empty() { "شخصية" } else { &doc.name });
    bl["uuid"] = json!(next());
    bl["expanded"] = json!(true);
    bl["scale_compensation"] = json!(true);
    let mut sk = t["skeleton"].clone();
    sk["bones"] = Value::Array(bones);
    bl["skeleton"] = sk;
    bl["actions"] = Value::Array(actions.iter().map(|a| json!({"name": a, "pose": 0})).collect());
    // ترتيب الرسم المتحرك
    let ids_of: Vec<String> = top.iter().map(|v| v["uuid"].as_str().unwrap_or("").to_string()).collect();
    let order_at = |c: &render::FrameCtx| -> String {
        let mut o: Vec<usize> = vec![];
        for li in render::draw_order(&c.pose) { if let Some(&k) = top_of.get(&li) { if !o.contains(&k) { o.push(k); } } }
        for k in 0..ids_of.len() { if !o.contains(&k) { o.push(k); } }
        o.iter().map(|&k| ids_of[k].as_str()).collect::<Vec<_>>().join("|")
    };
    let orders: Vec<String> = ctxs.iter().map(order_at).collect();
    let plain = ids_of.join("|");
    let mut ch = bl["layer_ordering"].clone();
    if orders.iter().any(|o| *o != plain) { steps(&mut ch, json!(""), orders.iter().map(|o| json!(o))); }
    for (d, dial) in dials.iter().enumerate() {
        let o: Vec<String> = posed[d].iter().map(order_at).collect();
        if o.iter().any(|x| *x != o[0]) { action(&mut ch, &dial.action(), dial.steps.iter().zip(&o).map(|(&(f, _), x)| (f, json!(x))).collect()); }
    }
    bl["layer_ordering"] = ch;
    bl["layers"] = Value::Array(top);

    let mut root: Map<String, Value> = t["top"].as_object().cloned().unwrap_or_default();
    let mut pd = t["project_data"].clone();
    pd["width"] = json!(doc.width);
    pd["height"] = json!(doc.height);
    pd["fps"] = json!(doc.fps.max(1) as f32);
    pd["start_frame"] = json!(1);
    pd["end_frame"] = json!(n);
    pd["back_color"] = json!({"r": (doc.background >> 16) & 255, "g": (doc.background >> 8) & 255, "b": doc.background & 255, "a": 255});
    root.insert("doc_uuid".into(), json!(next()));
    root.insert("project_data".into(), pd);
    for k in ["created_date", "modified_date"] { root.insert(k.into(), json!("Thu Jan 01 00:00:00 2026")); }
    root.insert("styles".into(), json!([]));
    root.insert("animated_values".into(), t["animated_values"].clone());
    root.insert("documentviewstate".into(), t["documentviewstate"].clone());
    root.insert("thumbnail".into(), json!(""));
    root.insert("layers".into(), json!([bl]));

    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated); // بدون ZIP64: ملفات موهو zip عادي
    z.start_file("Project.mohoproj", o).map_err(|e| e.to_string())?;
    {
        // موهو يتعرف على الملف من رأسه: نكتب حقول الرأس أول شي وبنفس ترتيب ملفاته
        let mut head = String::from("{");
        for k in ["mime_type", "version", "major_version", "rev_version", "comment", "doc_uuid", "created_date", "modified_date", "project_data"] {
            if let Some(v) = root.remove(k) { head.push_str(&format!("\"{k}\":{v},")); }
        }
        let tree = head + &Value::Object(root).to_string()[1..];
        let mut w = std::io::BufWriter::new(&mut z);
        let err = |e: std::io::Error| e.to_string();
        let mut rest = tree.as_str();
        while let Some(a) = rest.find("\"@@R") {
            let after = &rest[a + 4..];
            let Some(b) = after.find("@@\"") else { break };
            let Some(mesh) = after[..b].parse::<usize>().ok().and_then(|i| raws.get_mut(i)) else { break };
            w.write_all(rest[..a].as_bytes()).map_err(err)?;
            w.write_all(mesh.as_bytes()).map_err(err)?;
            rest = &after[b + 3..];
        }
        w.write_all(rest.as_bytes()).map_err(err)?;
        w.flush().map_err(err)?;
    }
    let bytes = z.finish().map_err(|e| e.to_string())?.into_inner();

    let mut notes = vec![
        format!("انتقلت {} عظمة بأسمائها وتسلسلها، والرسم مربوط بيها، وحركتها مفاتيح قابلة للتعديل.", anchor),
        "موهو ما بي أوزان ناعمة مثل ريشة: كل نقطة مربوطة بعظمة وحدة، ونعومة المفاصل محفوظة بمفاتيح على النقاط بحركتك الحالية.".into(),
    ];
    if !seen.is_empty() { notes.push(format!("عصي التحكم صارت {} عظمة تحكم (Smart Bone).", seen.len())); }
    let smart = dials.iter().filter_map(|d| d.driver).collect::<std::collections::BTreeSet<_>>().len();
    if smart > 0 { notes.push(format!("العظام الذكية انتقلت: {smart} (دوّر العظمة بموهو وتشتغل).")); }
    if images { notes.push("الصور الملصقة (مو فكتور) ما انتقلت.".into()); }
    if effects { notes.push("مؤثرات الطبقات (ضبابية، توهج...) ما انتقلت.".into()); }
    if gradients { notes.push("التدرج اللوني صار لون واحد.".into()); }
    if shades { notes.push("التظليل الداخلي ما انتقل.".into()); }
    if doc.camera.is_some() || doc.tracks.iter().any(|t| t.target == Target::Camera) { notes.push("حركة الكاميرا ما انتقلت.".into()); }
    progress(1.0);
    Ok(Exported { bytes, ext: "moho", notes, frames: n })
}

/// بصمة الرسمة بدون المعرفات، حتى نعرف الرسمات المتطابقة.
fn drawing_key(v: &Value) -> String {
    fn strip(v: &Value) -> Value {
        match v {
            Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| k.as_str() != "uuid").map(|(k, v)| (k.clone(), strip(v))).collect()),
            Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
            v => v.clone(),
        }
    }
    strip(v).to_string()
}

fn group(t: &Value, name: &str, uid: String, mask: i64) -> Value {
    let mut g = t["group_layer"].clone();
    g["name"] = json!(name);
    g["uuid"] = json!(uid);
    g["group_mask"] = json!(mask);
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exchange::{export as ex, frame, Item, Target as T};
    use std::collections::HashMap;

    /// ذراع بعظمتين وعصا تحكم: يطلع هيكل حقيقي، ويرجع ينفتح بنفس الشكل بكل الإطارات.
    #[test]
    fn repeated_cells_become_one_switch_child() {
        let mut d = Document::new("c", 400, 300, 24, 12);
        let line = |y: f32| -> Stroke { serde_json::from_value(serde_json::json!({"id": 0, "color": 0xFF000000u32, "width": 4.0, "brush": "pen", "opacity": 1.0, "closed": false, "points": [{"x": 10.0, "y": y, "p": 1.0}, {"x": 200.0, "y": y, "p": 1.0}]})).unwrap() };
        let layer = d.layers.last().unwrap().id;
        let mut e = crate::Engine::new(d);
        for f in 0..12u32 {
            if f > 0 { e.exec(crate::command::Command::AddCell { layer, frame: f, copy: false }).unwrap(); }
            e.exec(crate::command::Command::AddStrokes { layer, frame: f, strokes: vec![line(if f % 2 == 0 { 50.0 } else { 90.0 })] }).unwrap();
        }
        assert_eq!(e.doc.layers.last().unwrap().cells.len(), 12);
        let ex = export_dials(&e.doc, false, false, |_| {}).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&ex.bytes)).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("Project.mohoproj").unwrap(), &mut text).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        fn switch(v: &Value) -> Option<&Value> { if v["type"] == "SwitchLayer" { return Some(v); } v["layers"].as_array()?.iter().find_map(switch) }
        let sw = switch(&v).expect("switch");
        assert_eq!(sw["layers"].as_array().unwrap().len(), 2, "رسمتين مكررات");
        assert_eq!(sw["switch_keys"]["val"].as_array().unwrap().len(), 12, "يتبدل كل إطار");
    }

    #[test]
    fn a_rigged_arm_keeps_its_bones_and_motion() {
        let mut d = Document::new("ذراع", 400, 200, 12, 5);
        let (a, b, lid, sid, cid) = (d.alloc(), d.alloc(), d.alloc(), d.alloc(), d.alloc());
        d.bones.push(Bone::new(a, "عضد", None, 80.0, 100.0, 0.0, 100.0));
        d.bones.push(Bone::new(b, "ساعد", Some(a), 100.0, 0.0, 0.0, 100.0));
        let pts: Vec<Pt> = [(80.0, 90.0), (180.0, 90.0), (280.0, 90.0), (280.0, 110.0), (180.0, 110.0), (80.0, 110.0)].iter().map(|(x, y)| Pt { x: *x, y: *y, p: 1.0 }).collect();
        let skin = [(a, a), (a, b), (b, b), (b, b), (a, b), (a, a)].iter().map(|&(p, q)| SkinW::two(p, 0.5, q, 0.5)).collect();
        let mut l = Layer::new_draw(lid, "ذراع");
        l.cells = vec![Cell { frame: 0, strokes: vec![Stroke { id: sid, color: 0xFF000000, width: 2.0, brush: Brush::Marker, opacity: 1.0, points: pts, fill: Some(0xFF00FF00), closed: true, skin: Some(skin), joints: None, flat_caps: false, gradient: None, shade: None, plus: None }] }];
        d.layers = vec![l];
        d.tracks.push(Track { target: Target::Bone(b), channel: Channel::Rot, keys: vec![Key { frame: 0.0, value: 0.0, interp: Interp::Linear }, Key { frame: 4.0, value: 1.2, interp: Interp::Linear }] });
        d.controllers.push(serde_json::from_value(serde_json::json!({"id": cid, "name": "رفع", "kind": "slider", "value": [0.0, 0.0], "ui": [0.0, 0.0, 1.0],
            "bindings": [{"target": {"type": "bone", "id": a}, "channel": "rot", "axis": "x", "scale": -0.5}]})).unwrap());
        // عظمة ذكية: تدوير «فم» ينزل طرف الذراع ٢٠ بكسل، ومفاتيحها على الخط الزمني
        let m = d.alloc();
        d.bones.push(Bone::new(m, "فم", None, 50.0, 40.0, 0.0, 30.0));
        d.smart_bones.push(serde_json::from_value(serde_json::json!({"bone": m, "name": "فم", "curve": [[0.0, 0.0], [1.0, 10.0]],
            "samples": [{"t": 0.0, "bones": [], "points": [], "switch": [], "vis": [], "z": []},
                        {"t": 10.0, "bones": [], "points": [[sid, [[0, 0], [0, 0], [0, 20], [0, 20], [0, 0], [0, 0]]]], "switch": [], "vis": [], "z": []}]})).unwrap());
        d.tracks.push(Track { target: Target::Bone(m), channel: Channel::Rot, keys: vec![Key { frame: 0.0, value: 0.0, interp: Interp::Linear }, Key { frame: 4.0, value: 1.0, interp: Interp::Linear }] });
        let out = ex(&d, &HashMap::new(), T::MohoBones, |_| {}).unwrap();
        let back = crate::io::decode(&crate::import::import_any("x.moho", &out.bytes).unwrap().0).unwrap().doc;
        assert!(back.bones.iter().any(|x| x.name == "عضد") && back.bones.iter().any(|x| x.name == "ساعد"));
        assert!(back.smart_bones.iter().any(|s| back.bone(s.bone).map_or(false, |b| b.name == "فم")), "العظمة الذكية ما انتقلت");
        assert!(back.smart_bones.iter().any(|s| back.bone(s.bone).map_or(false, |b| b.name == "رفع")), "ماكو عظمة تحكم");
        let green = |d: &Document, f: f32| -> Vec<(f32, f32)> { frame(d, f).iter().flat_map(|l| l.items.iter()).find_map(|it| match it { Item::Poly { color, pts, .. } if *color & 0xFFFFFF == 0x00FF00 => Some(pts.clone()), _ => None }).unwrap_or_default() };
        let ends = |p: &[(f32, f32)]| (p.iter().map(|p| p.0).fold(f32::MIN, f32::max), p.iter().map(|p| p.1).fold(f32::MIN, f32::max));
        for f in [0.0, 2.0, 4.0] {
            let (x, y) = (ends(&green(&d, f)), ends(&green(&back, f)));
            assert!((x.0 - y.0).abs() < 1.5 && (x.1 - y.1).abs() < 1.5, "إطار {f}: {x:?} ← {y:?}");
        }
    }
}
