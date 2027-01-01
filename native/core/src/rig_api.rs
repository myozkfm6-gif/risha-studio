//! واجهة JSON لاستوديو العظام: التحليل، البناء التلقائي، الربط، الأوزان، الشجرة، العصي، الاتجاهات.
//! كل تعديل يمر عبر أمر قابل للتراجع (Snapshot أو SetKey).
use crate::anim;
use crate::autorig;
use crate::character;
use crate::command::Command;
use crate::control;
use crate::model::*;
use crate::rig;
use crate::weights;
use crate::Engine;
use serde_json::{json, Value};
use std::collections::HashMap;

fn f(v: &Value, k: &str) -> Result<f32, String> {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).ok_or(format!("حقل ناقص: {k}"))
}
fn u(v: &Value, k: &str) -> Result<u64, String> {
    v.get(k).and_then(|x| x.as_u64()).ok_or(format!("حقل ناقص: {k}"))
}
fn ids(v: &Value, k: &str) -> Option<Vec<Id>> {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
}
fn s(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from)
}

/// الشخصية المطلوبة بالمشهد (who): رقم أو اسم.
fn who(a: &Value) -> Option<String> { a.get("who").and_then(|v| v.as_str().map(|s| s.to_string()).or_else(|| v.as_u64().map(|n| n.to_string()))) }

impl Engine {
    /// يطبّق نسخة معدّلة من المشروع كأمر واحد قابل للتراجع.
    pub(crate) fn commit_doc(&mut self, d: Document) -> Result<(), String> {
        d.validate()?;
        self.exec(Command::Snapshot { doc: Box::new(d) })?;
        Ok(())
    }

    fn put_sound(&mut self, name: &str, pcm: &[f32], start: f32, volume: f32) -> Result<Value, String> {
        let asset = self.add_asset(name, "audio/wav", 1, 1, crate::sfx::wav(pcm));
        let mut clips = self.doc.audio.clone();
        clips.push(AudioClip { id: 0, asset, name: name.into(), start: start.max(0.0), volume: volume.clamp(0.0, 2.0), trim: 0.0, muted: false, ..Default::default() });
        self.exec(Command::SetAudio { clips })?;
        Ok(json!(self.doc.audio.last().map(|c| c.id)))
    }

    pub(crate) fn edit<T>(&mut self, op: impl FnOnce(&mut Document) -> Result<T, String>) -> Result<T, String> {
        let mut d = self.doc.clone();
        let r = op(&mut d)?;
        // الخط الزمني المقفول: أي تعديل على المفاتيح ينرفض
        if d.tracks != self.doc.tracks && crate::more::read(&self.doc).locked_time { return Err(crate::more::LOCKED.into()); }
        self.commit_doc(d)?;
        Ok(r)
    }

    /// أدوات تشتغل على خلية الرسم الحالية لطبقة.
    fn line_tool(&mut self, method: &str, a: &Value) -> Result<Value, String> {
        use crate::moho_extras as x;
        let layer = u(a, "layer")?;
        let frame = f(a, "frame")?.max(0.0);
        let sel: std::collections::BTreeSet<Id> = ids(a, "ids").unwrap_or_default().into_iter().collect();
        let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
        if l.locked || l.kind != LayerKind::Draw { return Err("اختار طبقة رسم مفتوحة".into()); }
        let ci = Document::cell_index_at(l, frame as u32).ok_or("ماكو رسم بهالإطار")?;
        // أماكن النقاط مثل ما تبين على الشاشة (لأداة إخفاء الحافة)
        let ctx = crate::render::frame_ctx(&self.doc, frame);
        let posed: std::collections::HashMap<Id, Vec<(f32, f32)>> = l.cells[ci].strokes.iter()
            .map(|s| (s.id, crate::render::posed_points(&self.doc, &ctx, l, s).iter().map(|p| (p.0, p.1)).collect())).collect();
        let method = method.to_string();
        self.edit(|d| {
            let mut next = d.next_id;
            let li = d.layer_index(layer).ok_or("الطبقة غير موجودة")?;
            let v = &mut d.layers[li].cells[ci].strokes;
            let mut alloc = || { let id = next; next += 1; id };
            let picked = |v: &[Stroke]| -> Vec<Stroke> { v.iter().filter(|s| sel.contains(&s.id)).cloned().collect() };
            let n = match method.as_str() {
                "hide_edge" => {
                    let (x0, y0, r) = (f(a, "x")?, f(a, "y")?, f(a, "r")?.clamp(1.0, 500.0));
                    let n = x::hide_edge(v, &mut alloc, |s, i| posed.get(&s.id).and_then(|p| p.get(i)).is_some_and(|p| (p.0 - x0).hypot(p.1 - y0) <= r));
                    if n == 0 { return Err("ماكو حافة بهالمكان".into()); }
                    n
                }
                "join_strokes" => x::join(v, &sel, f(a, "weld").unwrap_or(6.0))?,
                "along_path" => {
                    // الأطول المحدد هو المسار، والباقي هو الزخرفة
                    let mut all = picked(v);
                    if all.len() < 2 { return Err("حدد المسار (خط طويل) ومعاه الشكل الي يتكرر".into()); }
                    let long = |s: &Stroke| s.points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).sum::<f32>();
                    let k = (0..all.len()).filter(|&i| !all[i].closed).max_by(|&i, &j| long(&all[i]).total_cmp(&long(&all[j]))).ok_or("المسار لازم خط مفتوح")?;
                    let path = all.remove(k);
                    let count = a.get("count").and_then(|v| v.as_u64()).unwrap_or(8).clamp(1, 200) as usize;
                    let made = x::along(&all, &path.points, count, f(a, "taper").unwrap_or(1.0).clamp(0.05, 4.0));
                    let n = made.len();
                    v.retain(|s| !sel.contains(&s.id));
                    for mut s in made { s.id = alloc(); v.push(s); }
                    n
                }
                "sketch_lines" => {
                    let from = picked(v);
                    if from.is_empty() { return Err("حدد خطوط أول".into()); }
                    let mut n = 0;
                    for s in from {
                        for mut c in x::sketch(&s, a.get("copies").and_then(|v| v.as_u64()).unwrap_or(2) as usize, f(a, "jitter").unwrap_or(3.0).clamp(0.2, 30.0)) { c.id = alloc(); v.push(c); n += 1; }
                    }
                    n
                }
                _ => {
                    let eps = f(a, "amount").unwrap_or(1.5).clamp(0.2, 20.0);
                    let mut n = 0;
                    for s in v.iter_mut().filter(|s| (sel.is_empty() || sel.contains(&s.id)) && s.joints.is_none() && s.skin.is_none() && s.points.len() > 3) {
                        let q = crate::stroke::simplify(&s.points, eps);
                        if q.len() < s.points.len() { n += s.points.len() - q.len(); s.points = q; }
                    }
                    n
                }
            };
            d.next_id = next;
            Ok(n)
        }).map(|n| json!({"count": n}))
    }

    pub(crate) fn rig_call(&mut self, method: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match method {
            "analyze_character" => {
                let only = ids(a, "layers");
                Ok(serde_json::to_value(character::analyze(&self.doc, only.as_deref())).unwrap())
            }
            "set_character" => {
                let kind = s(a, "kind");
                if let Some(k) = &kind {
                    if !character::KINDS.contains(&k.as_str()) {
                        return Some(Err(format!("نوع غير معروف: {k}")));
                    }
                }
                self.edit(|d| { d.character = kind; Ok(()) }).map(|_| Value::Null)
            }
            "set_layer_meta" => (|| {
                let layer = u(a, "layer")?;
                self.edit(|d| {
                    let l = d.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
                    if let Some(p) = a.get("part") { l.part = p.as_str().map(String::from); }
                    if let Some(p) = a.get("view") { l.view = p.as_str().map(String::from); }
                    if let Some(p) = a.get("group") { l.group = p.as_str().map(String::from); }
                    if let Some(p) = a.get("pivot") {
                        l.pivot = p.as_array().and_then(|v| Some([v.first()?.as_f64()? as f32, v.get(1)?.as_f64()? as f32]));
                    }
                    Ok(Value::Null)
                })
            })(),
            "auto_build_skeleton" => (|| {
                let replace = a.get("replace").and_then(|v| v.as_bool()).unwrap_or(false);
                let mut src = self.doc.clone();
                if let Some(k) = s(a, "kind") {
                    src.character = Some(k);
                }
                let an = character::analyze(&src, ids(a, "layers").as_deref());
                let (d, rep) = autorig::build(&src, &an, replace)?;
                self.commit_doc(d)?;
                Ok(json!({"report": rep, "analysis": an}))
            })(),
            "auto_bind_layers" => (|| {
                // يربط الطبقات المحددة (أو غير المربوطة) بالعظمة المطابقة لجزئها، وإلا بأقرب عظمة
                if self.doc.bones.is_empty() {
                    return Err("ابنِ الهيكل أو أضف عظاماً أولاً".into());
                }
                let only = ids(a, "layers");
                let force = a.get("force").and_then(|v| v.as_bool()).unwrap_or(false);
                let an = character::analyze(&self.doc, only.as_deref());
                self.edit(|d| {
                    let rest = rig::world(d, &rig::rest_locals(d));
                    let mut bound = vec![];
                    let mut skipped = vec![];
                    for p in &an.parts {
                        if p.part == "background" { continue; }
                        let Some(l) = d.layer(p.layer) else { continue };
                        let already = l.bone.is_some() || l.cells.iter().any(|c| c.strokes.iter().any(|s| s.skin.is_some()));
                        if already && !force {
                            skipped.push(p.layer);
                            continue;
                        }
                        let by_part: Vec<Id> = d.bones.iter().filter(|b| b.part.as_deref() == Some(p.part.as_str())).map(|b| b.id).collect();
                        let bones = if !by_part.is_empty() {
                            by_part
                        } else {
                            let g = character::geometry(d, l).ok_or("طبقة فارغة")?;
                            match rig::pick_bone(d, &rest, g.cx, g.cy) { Some((i, _)) => vec![d.bones[i].id], None => continue }
                        };
                        autorig::bind_layer(d, p.layer, &bones)?;
                        bound.push(json!({"layer": p.layer, "bones": bones}));
                    }
                    Ok(json!({"bound": bound, "skipped_existing": skipped}))
                })
            })(),
            "bind_layer_to" => (|| {
                let layer = u(a, "layer")?;
                let bones = ids(a, "bones").ok_or("حقل ناقص: bones")?;
                self.edit(|d| autorig::bind_layer(d, layer, &bones)).map(|_| Value::Null)
            })(),
            "unbind_layer" => (|| {
                let layer = u(a, "layer")?;
                self.edit(|d| {
                    // نحافظ على مكان الصورة بالمشهد عند فك الربط
                    let ctx = crate::render::frame_ctx(d, -1.0);
                    let li = d.layer_index(layer).ok_or("الطبقة غير موجودة")?;
                    let bi = d.layers[li].bone.and_then(|b| d.bone_index(b));
                    if let (Some(bi), Some(img)) = (bi, d.layers[li].image.as_mut()) {
                        let m = ctx.world[bi].mul(&crate::geom::Affine::trs(img.x, img.y, img.rot, img.sx, img.sy));
                        img.x = m.tx; img.y = m.ty; img.rot = m.angle();
                        let (sx, sy) = m.scale_xy(); img.sx = sx; img.sy = sy;
                    }
                    let l = &mut d.layers[li];
                    l.bone = None;
                    for c in l.cells.iter_mut() { for s in c.strokes.iter_mut() { s.skin = None; } }
                    Ok(Value::Null)
                })
            })(),
            "auto_weight" => (|| {
                let layer = u(a, "layer")?;
                let bones = ids(a, "bones");
                self.edit(|d| weights::auto(d, layer, bones.as_deref())).map(|n| json!({"points": n}))
            })(),
            "weight_paint" => (|| {
                let (layer, bone) = (u(a, "layer")?, u(a, "bone")?);
                let (x, y, r, st) = (f(a, "x")?, f(a, "y")?, f(a, "radius").unwrap_or(30.0), f(a, "strength").unwrap_or(0.2));
                self.edit(|d| weights::paint(d, layer, bone, x, y, r, st)).map(|n| json!({"points": n}))
            })(),
            "weight_smooth" => (|| {
                let layer = u(a, "layer")?;
                let it = a.get("iterations").and_then(|v| v.as_u64()).unwrap_or(2).min(200) as usize;
                self.edit(|d| weights::smooth(d, layer, it)).map(|n| json!({"points": n}))
            })(),
            "weight_normalize" => (|| {
                let layer = u(a, "layer")?;
                self.edit(|d| weights::normalize(d, layer)).map(|n| json!({"points": n}))
            })(),
            "weight_copy" => (|| {
                let (from, to) = (u(a, "from")?, u(a, "to")?);
                let mirror = if a.get("mirror").and_then(|v| v.as_bool()).unwrap_or(false) { Some(f(a, "cx").unwrap_or(self.doc.width as f32 / 2.0)) } else { None };
                self.edit(|d| weights::transfer(d, from, to, mirror)).map(|n| json!({"points": n}))
            })(),
            "weight_influence" => (|| {
                let (layer, bone) = (u(a, "layer")?, u(a, "bone")?);
                Ok(json!(weights::influence(&self.doc, layer, bone)))
            })(),
            "joint_test" => Ok(serde_json::to_value(weights::joint_test(&self.doc, f(a, "angle").unwrap_or(1.0))).unwrap()),
            "add_chain" => (|| {
                let parent = a.get("parent").and_then(|v| v.as_u64());
                let pts: Vec<(f32, f32)> = a.get("points").and_then(|v| v.as_array()).ok_or("حقل ناقص: points")?
                    .iter().filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))).collect();
                let names: Vec<String> = a.get("names").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let layers = ids(a, "bind");
                self.edit(|d| {
                    let ch = autorig::chain(d, parent, &pts, &names)?;
                    if let Some(ls) = &layers {
                        for l in ls { autorig::bind_layer(d, *l, &ch)?; }
                    }
                    Ok(json!({"bones": ch}))
                })
            })(),
            // ── أدراج العظام ──
            // الأدراج ويا زاوية كل عظمة (بالدرجات) بالإطار المطلوب
            "missing_audio" => Ok(serde_json::json!(self.doc.missing_audio)),
            "resolve_missing_audio" => {
                // المستخدم اختار الصوت الناقص (أو ما يريده): ينشال من القائمة
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.edit(|d| { d.missing_audio.retain(|m| m.name != name); Ok(()) }).map(|_| serde_json::json!(self.doc.missing_audio))
            }
            "drawers_get" => {
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let mut sets = self.doc.drawers.clone();
                crate::drawers::clean(&self.doc, &mut sets);
                let p = anim::evaluate_keys(&self.doc, frame);
                let mut bones = serde_json::Map::new();
                for (bi, b) in self.doc.bones.iter().enumerate() {
                    let keyed = self.doc.tracks.iter().any(|t| t.target == Target::Bone(b.id) && t.channel == Channel::Rot && t.keys.iter().any(|k| (k.frame - frame).abs() < 0.5));
                    let smart = self.doc.smart_bones.iter().find(|s| s.bone == b.id).map(|s| s.name.clone());
                    bones.insert(b.id.to_string(), json!({"name": b.name, "deg": p.locals.get(bi).map_or(0.0, |l| l.rot.to_degrees()),
                        "rest": b.rot.to_degrees(), "hidden": b.hidden, "smart": smart, "keyed": keyed}));
                }
                Ok(json!({"sets": sets, "bones": bones}))
            }
            "drawers_set" => (|| {
                let mut sets: Vec<DrawerSet> = serde_json::from_value(a.get("sets").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                crate::drawers::clean(&self.doc, &mut sets);
                self.edit(|d| { d.drawers = sets; Ok(()) }).map(|_| Value::Null)
            })(),
            "drawers_auto" => (|| {
                let smart_only = a.get("smart_only").and_then(|v| v.as_bool()).unwrap_or(true);
                let sets = crate::drawers::auto(&self.doc, smart_only);
                let n = sets.iter().map(|s| s.drawers.iter().map(|d| d.bones.len()).sum::<usize>()).sum::<usize>();
                self.edit(|d| { d.drawers = sets; Ok(()) })?;
                Ok(json!(n))
            })(),
            // زاوية عظمة بالدرجات ← مفتاح دوران بهالإطار
            "drawer_key" => (|| {
                let bone = u(a, "bone")?;
                if self.doc.bone(bone).is_none() { return Err("العظمة غير موجودة".into()); }
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as f32;
                let deg = f(a, "deg")?;
                self.exec(Command::SetKey { target: Target::Bone(bone), channel: Channel::Rot, frame, value: deg.to_radians(), interp: Interp::Linear })
            })(),
            // تصفير عظام الدرج: كل عظمة ترجع لزاوية راحتها بهالإطار (أمر واحد بالتراجع)
            "drawer_zero" => (|| {
                let list = ids(a, "bones").ok_or("bones")?;
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as f32;
                let cmds: Vec<Command> = list.iter().filter_map(|id| self.doc.bone(*id)).map(|b| Command::SetKey { target: Target::Bone(b.id), channel: Channel::Rot, frame, value: b.rot, interp: Interp::Linear }).collect();
                let n = cmds.len();
                if n > 0 { self.exec(Command::Batch { cmds })?; }
                Ok(json!(n))
            })(),
            // إخفاء/إظهار عظام درج على اللوحة
            "drawer_hide" => (|| {
                let list = ids(a, "bones").ok_or("bones")?;
                let hide = a.get("hide").and_then(|v| v.as_bool()).unwrap_or(true);
                self.edit(|d| { for b in d.bones.iter_mut() { if list.contains(&b.id) { b.hidden = hide; } } Ok(()) }).map(|_| Value::Null)
            })(),
            "bone_set" => (|| {
                let bone = u(a, "bone")?;
                self.edit(|d| {
                    if let Some(p) = a.get("parent") {
                        let np = p.as_u64();
                        if !rig::can_parent(d, bone, np) { return Err("هذا الأب يسبب حلقة".into()); }
                        // نحافظ على مكان العظمة بالمشهد عند تغيير الأب
                        let rest = rig::world(d, &rig::rest_locals(d));
                        let bi = d.bone_index(bone).ok_or("العظمة غير موجودة")?;
                        let w = rest[bi];
                        let pw = match np { Some(p) => rest[d.bone_index(p).ok_or("الأب غير موجود")?], None => crate::geom::Affine::IDENTITY };
                        let l = pw.invert().unwrap_or_default().mul(&w);
                        let b = &mut d.bones[bi];
                        b.parent = np; b.x = l.tx; b.y = l.ty; b.rot = l.angle();
                    }
                    let b = d.bone_mut(bone).ok_or("العظمة غير موجودة")?;
                    if let Some(v) = a.get("locked").and_then(|v| v.as_bool()) { b.locked = v; }
                    if let Some(v) = a.get("hidden").and_then(|v| v.as_bool()) { b.hidden = v; }
                    if let Some(v) = a.get("squash").and_then(|v| v.as_f64()) { b.squash = (v as f32).clamp(0.0, 4.0); }
                    if let Some(v) = a.get("fixed_angle").and_then(|v| v.as_bool()) { b.fixed_angle = v; }
                    if let Some(v) = a.get("group") { b.group = v.as_str().map(String::from); }
                    if let Some(v) = a.get("color").and_then(|v| v.as_u64()) { b.color = v as u32; }
                    if let Some(v) = a.get("name").and_then(|v| v.as_str()) { if !v.trim().is_empty() { b.name = v.trim().into(); } }
                    if let Some(v) = a.get("length").and_then(|v| v.as_f64()) { b.length = (v as f32).max(2.0); }
                    if let Some(v) = a.get("part") { b.part = v.as_str().map(String::from); }
                    if let Some(v) = a.get("limit") {
                        b.limit = v.as_array().and_then(|x| Some([x.first()?.as_f64()? as f32, x.get(1)?.as_f64()? as f32]));
                    }
                    Ok(Value::Null)
                })
            })(),
            // قلب العظمة من إطار وطالع (القندرة تدور لليمين لما الشخصية تلتفت)، والي وراها ينقلب وياها
            "bone_flip" => (|| {
                let bone = u(a, "bone")?;
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as f32;
                self.edit(|d| {
                    let rest = d.bone(bone).ok_or("العظمة غير موجودة")?.sy;
                    let target = Target::Bone(bone);
                    let ti = match d.tracks.iter().position(|t| t.target == target && t.channel == Channel::Sy) {
                        Some(i) => i,
                        None => { d.tracks.push(Track { target, channel: Channel::Sy, keys: vec![] }); d.tracks.len() - 1 }
                    };
                    let keys = &mut d.tracks[ti].keys;
                    let now = crate::anim::sample(keys, frame, false).unwrap_or(rest);
                    if keys.is_empty() && frame > 0.0 { keys.push(Key { frame: 0.0, value: rest, interp: Interp::Step }); }
                    crate::anim::upsert_key(keys, Key { frame, value: -now, interp: Interp::Step });
                    // المفتاح الي قبله يقفز بدون ما تنضغط العظمة
                    if let Some(k) = keys.iter_mut().filter(|k| k.frame < frame).last() { k.interp = Interp::Step; }
                    Ok(json!({"flipped": -now < 0.0}))
                })
            })(),
            "duplicate_bone" => (|| {
                let bone = u(a, "bone")?;
                self.edit(|d| {
                    let src = d.bone(bone).ok_or("العظمة غير موجودة")?.clone();
                    let id = d.alloc();
                    let mut b = src.clone();
                    b.id = id;
                    b.name = format!("{} نسخة", src.name);
                    b.y += 12.0;
                    d.bones.push(b);
                    Ok(json!({"id": id}))
                })
            })(),
            // وزّع حركة العظام على كل العظام بنفس الاسم (شخصية بعدة زوايا، كل زاوية بهيكلها): تتحرك الزوايا كلها سوا
            "copy_to_twins" => (|| {
                let d = &self.doc;
                let sel = a.get("bone").and_then(|v| v.as_u64());
                let up = |mut i: usize| { let mut n = 0; while let Some(p) = d.bones[i].parent.and_then(|p| d.bone_index(p)) { i = p; n += 1; if n > 999 { break; } } i };
                let sel_root = sel.and_then(|b| d.bone_index(b)).map(up);
                let moving = |b: Id| d.tracks.iter().any(|t| t.target == Target::Bone(b) && t.keys.windows(2).any(|w| (w[0].value - w[1].value).abs() > 1e-4));
                let w = rig::world(d, &rig::rest_locals(d));
                let dir = |i: usize| w[i].b.atan2(w[i].a);
                let wrap = |x: f32| x.sin().atan2(x.cos()).abs();
                let mut names: HashMap<&str, Vec<usize>> = HashMap::new();
                for (i, b) in d.bones.iter().enumerate() { names.entry(b.name.trim()).or_default().push(i); }
                let mut pairs: Vec<(usize, usize)> = Vec::new();
                for (_, l) in names.iter().filter(|(n, l)| !n.is_empty() && l.len() > 1) {
                    let live: Vec<usize> = l.iter().cloned().filter(|i| moving(d.bones[*i].id)).collect();
                    // الأصل: الي بشجرة العظمة المختارة، أو الوحيد الي يتحرك
                    let src = live.iter().find(|i| Some(up(**i)) == sel_root).or(if live.len() == 1 { live.first() } else { None });
                    if let Some(&s) = src { pairs.extend(l.iter().filter(|i| **i != s && up(**i) != up(s)).map(|i| (s, *i))); }
                }
                // الزاوية المعكوسة (تباوع لليسار) تاخذ الحركة معكوسة: نقارن اتجاهات العظام بوضع الراحة لكل هيكل
                let mut vote: HashMap<(usize, usize), f32> = HashMap::new();
                for (s, t) in &pairs { *vote.entry((up(*s), up(*t))).or_default() += wrap(dir(*t) - dir(*s)) - wrap(dir(*t) - (std::f32::consts::PI - dir(*s))); }
                let mut tracks: Vec<Track> = d.tracks.iter().filter(|t| !pairs.iter().any(|(_, k)| t.target == Target::Bone(d.bones[*k].id))).cloned().collect();
                let mut n = 0;
                for (s, t) in &pairs {
                    let (b, q) = (&d.bones[*s], &d.bones[*t]);
                    let flip = vote[&(up(*s), up(*t))] > 0.05;
                    let k = if b.length > 1.0 && q.length > 1.0 { (q.length / b.length).clamp(0.2, 5.0) } else { 1.0 };
                    // داخل الشجرة إحداثيات الأب المعكوس تنعكس بـy، والجذر على الورقة ينعكس بـx
                    let (fx, fy) = match (flip, q.parent.is_some()) { (false, _) => (1.0, 1.0), (true, true) => (1.0, -1.0), (true, false) => (-1.0, 1.0) };
                    for tr in d.tracks.iter().filter(|t| t.target == Target::Bone(b.id)) {
                        let (rs, rt, m) = match tr.channel {
                            Channel::X => (b.x, q.x, k * fx), Channel::Y => (b.y, q.y, k * fy),
                            Channel::Rot => (b.rot, q.rot, if flip { -1.0 } else { 1.0 }),
                            Channel::Sx => (b.sx, q.sx, if b.sx.abs() > 1e-4 { q.sx / b.sx } else { 1.0 }), Channel::Sy => (b.sy, q.sy, if b.sy.abs() > 1e-4 { q.sy / b.sy } else { 1.0 }),
                            _ => continue,
                        };
                        let mut c = tr.clone();
                        c.target = Target::Bone(q.id);
                        for key in &mut c.keys { key.value = rt + (key.value - rs) * m; }
                        tracks.push(c); n += 1;
                    }
                }
                if n == 0 { return Err("ماكو عظام متحركة إلها توأم بنفس الاسم بهيكل ثاني. حرّك زاوية وحدة أولاً".into()); }
                let bones = pairs.len();
                self.exec(Command::ReplaceTracks { tracks })?;
                Ok(json!({"bones": bones, "tracks": n}))
            })(),
            "mirror_bone" => (|| {
                let bone = u(a, "bone")?;
                let cx = f(a, "cx").unwrap_or(self.doc.width as f32 / 2.0);
                self.edit(|d| autorig::mirror_bone(d, bone, cx)).map(|v| json!({"bones": v}))
            })(),
            "mirror_limb" => (|| {
                let bone = u(a, "bone")?;
                let cx = a.get("cx").and_then(|v| v.as_f64()).map(|v| v as f32);
                self.edit(|d| autorig::mirror_limb(d, bone, cx)).map(|(b, n)| json!({"bones": b, "strokes": n}))
            })(),
            "auto_name_bones" => self.edit(|d| Ok(autorig::auto_name(d))).map(|n| json!({"renamed": n})),
            "skeleton_tree" => Ok(self.skeleton_tree()),
            "controllers" => (|| {
                let frame = f(a, "frame").unwrap_or(0.0);
                let pose = anim::evaluate(&self.doc, frame);
                Ok(json!(self.doc.controllers.iter().enumerate().map(|(i, c)| json!({
                    "id": c.id, "name": c.name, "kind": c.kind, "value": pose.controllers[i], "rest": c.value, "ui": c.ui,
                    "visible": c.visible, "locked": c.locked, "bindings": c.bindings.len(), "actions": c.actions.len(),
                    "dial": !c.bindings.is_empty() && c.bindings.iter().all(|b| b.axis == crate::model::Axis::Angle),
                    "keyed": self.doc.tracks.iter().any(|t| t.target == Target::Controller(c.id)),
                })).collect::<Vec<_>>()))
            })(),
            "controller_detail" => (|| {
                let id = u(a, "id")?;
                Ok(serde_json::to_value(self.doc.controller(id).ok_or("وحدة التحكم غير موجودة")?).unwrap())
            })(),
            "add_controller" => (|| {
                let name = s(a, "name").unwrap_or_else(|| "عصا".into());
                let kind = s(a, "kind").unwrap_or_else(|| "custom".into());
                let bones = ids(a, "bones").unwrap_or_default();
                self.edit(|d| {
                    let id = d.alloc();
                    let n = d.controllers.len() as f32;
                    // قالب افتراضي: X يلف العظمة الأولى، Y يلف الثانية (أو يكبّر الأولى)
                    let mut bindings = vec![];
                    if let Some(b0) = bones.first() {
                        match bones.get(1) {
                            Some(b1) => {
                                bindings.push(CtlBinding { target: Target::Bone(*b0), channel: Channel::Rot, axis: Axis::X, scale: 0.6, offset: 0.0 });
                                bindings.push(CtlBinding { target: Target::Bone(*b1), channel: Channel::Rot, axis: Axis::Y, scale: 0.8, offset: 0.0 });
                            }
                            // عظمة وحدة: عجلة دوران كاملة 360° — زاوية المقبض حول المركز = دوران العظمة
                            None => bindings.push(CtlBinding { target: Target::Bone(*b0), channel: Channel::Rot, axis: Axis::Angle, scale: 1.0, offset: 0.0 }),
                        }
                    }
                    d.controllers.push(Controller { id, name, kind, value: [0.0, 0.0], ui: [0.85, 0.15 + (n % 6.0) * 0.14, 46.0],
                        visible: true, locked: false, bindings, actions: vec![] });
                    Ok(json!({"id": id}))
                })
            })(),
            "controller_dial" => (|| {
                // يحوّل العصا لعجلة 360°: كل روابط الدوران تصير على زاوية المقبض (بنفس الاتجاه)
                let id = u(a, "id")?;
                self.edit(|d| {
                    let c = d.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                    let mut seen = std::collections::HashSet::new();
                    let mut nb = vec![];
                    for b in c.bindings.iter() {
                        if b.channel == Channel::Rot && seen.insert(format!("{:?}", b.target)) {
                            nb.push(CtlBinding { target: b.target, channel: Channel::Rot, axis: Axis::Angle, scale: if b.scale < 0.0 { -1.0 } else { 1.0 }, offset: 0.0 });
                        }
                    }
                    if nb.is_empty() { return Err("العصا ما بيها دوران عظمة".into()); }
                    c.bindings = nb;
                    c.value = [0.0, 0.0];
                    Ok(Value::Null)
                })
            })(),
            "generate_controllers" => self.edit(|d| Ok(crate::control_gen::generate(d))).map(|n| json!({"added": n})),
            "generate_bone_sticks" => self.edit(|d| Ok(crate::control_gen::generate_all(d))).map(|n| json!({"added": n})),
            "remove_bone_sticks" => self.edit(|d| Ok(crate::control_gen::remove_all_bone_sticks(d))).map(|n| json!({"removed": n})),
            "controller_set" => (|| {
                let id = u(a, "id")?;
                self.edit(|d| {
                    let c = d.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                    if let Some(v) = s(a, "name") { c.name = v; }
                    if let Some(v) = s(a, "kind") { c.kind = v; }
                    if let Some(v) = a.get("visible").and_then(|v| v.as_bool()) { c.visible = v; }
                    if let Some(v) = a.get("locked").and_then(|v| v.as_bool()) { c.locked = v; }
                    if let Some(v) = a.get("ui").and_then(|v| v.as_array()) {
                        for (i, x) in v.iter().take(3).enumerate() { if let Some(x) = x.as_f64() { c.ui[i] = x as f32; } }
                        c.ui[2] = c.ui[2].clamp(28.0, 140.0);
                    }
                    if let Some(v) = a.get("rest").and_then(|v| v.as_array()) {
                        c.value = control::clamp_knob(v.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32, v.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32);
                    }
                    if let Some(v) = a.get("bindings") {
                        c.bindings = serde_json::from_value(v.clone()).map_err(|e| format!("روابط غير صالحة: {e}"))?;
                    }
                    Ok(Value::Null)
                })
            })(),
            "controller_remove" => (|| {
                let id = u(a, "id")?;
                self.edit(|d| {
                    let n = d.controllers.len();
                    d.controllers.retain(|c| c.id != id);
                    if n == d.controllers.len() { return Err("وحدة التحكم غير موجودة".into()); }
                    d.tracks.retain(|t| t.target != Target::Controller(id));
                    for vs in d.view_sets.iter_mut() { if vs.controller == Some(id) { vs.controller = None; } }
                    Ok(Value::Null)
                })
            })(),
            "controller_drag" => (|| {
                // معاينة حية أثناء السحب (بدون سجل)؛ الإفلات يسجّل الأمر الحقيقي.
                let id = u(a, "id")?;
                let v = control::clamp_knob(f(a, "x")?, f(a, "y")?);
                let c = self.doc.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                if c.locked { return Err("العصا مقفولة".into()); }
                let v = control::dial_knob(c, v);
                if self.drag_origin.as_ref().map_or(true, |o| o.0 != id) {
                    self.drag_origin = Some((id, c.value, self.doc.tracks.iter().filter(|t| t.target == Target::Controller(id)).cloned().collect()));
                }
                // أثناء السحب نعطّل مسارات العصا حتى تظهر القيمة المسحوبة
                self.doc.tracks.retain(|t| t.target != Target::Controller(id));
                self.doc.controllers.iter_mut().find(|c| c.id == id).unwrap().value = v;
                self.revision += 1;
                Ok(json!(v))
            })(),
            "controller_release" => (|| {
                let id = u(a, "id")?;
                let v = control::clamp_knob(f(a, "x")?, f(a, "y")?);
                let v = self.doc.controllers.iter().find(|c| c.id == id).map_or(v, |c| control::dial_knob(c, v));
                let key = a.get("key").and_then(|v| v.as_bool()).unwrap_or(false);
                let frame = f(a, "frame").unwrap_or(0.0).max(0.0).round();
                // نرجع الحالة الأصلية ثم ننفذ الأمر الحقيقي حتى يكون قابلاً للتراجع
                if let Some((oid, val, tracks)) = self.drag_origin.take() {
                    if oid == id {
                        if let Some(c) = self.doc.controllers.iter_mut().find(|c| c.id == id) { c.value = val; }
                        self.doc.tracks.extend(tracks);
                    }
                }
                if key {
                    let mut cmds = vec![];
                    // أول مفتاح بعد الإطار صفر: نثبّت القيمة السابقة بالإطار صفر حتى تكون حركة لا تغييراً ثابتاً
                    if frame > 0.0 && !self.doc.tracks.iter().any(|t| t.target == Target::Controller(id)) {
                        let ci = self.doc.controllers.iter().position(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                        let prev = anim::evaluate(&self.doc, 0.0).controllers[ci];
                        cmds.push(Command::SetKey { target: Target::Controller(id), channel: Channel::X, frame: 0.0, value: prev[0], interp: Interp::Ease });
                        cmds.push(Command::SetKey { target: Target::Controller(id), channel: Channel::Y, frame: 0.0, value: prev[1], interp: Interp::Ease });
                    }
                    cmds.push(Command::SetKey { target: Target::Controller(id), channel: Channel::X, frame, value: v[0], interp: Interp::Ease });
                    cmds.push(Command::SetKey { target: Target::Controller(id), channel: Channel::Y, frame, value: v[1], interp: Interp::Ease });
                    self.exec(Command::Batch { cmds })?;
                } else {
                    self.edit(|d| {
                        let c = d.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                        c.value = v;
                        Ok(())
                    })?;
                }
                Ok(json!(v))
            })(),
            "record_action" => (|| {
                // يحوّل الوضعية المضبوطة بهذا الإطار (مفاتيح العظام) إلى حالة مسجلة للعصا عند موضع المقبض.
                let id = u(a, "id")?;
                let frame = f(a, "frame").unwrap_or(0.0).max(0.0).round();
                let at = match a.get("at").and_then(|v| v.as_array()) {
                    Some(v) => control::clamp_knob(v.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32, v.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32),
                    None => {
                        let ci = self.doc.controllers.iter().position(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                        anim::evaluate(&self.doc, frame).controllers[ci]
                    }
                };
                self.edit(|d| {
                    let with = anim::evaluate(d, frame);
                    let mut without_doc = d.clone();
                    for t in without_doc.tracks.iter_mut() {
                        if matches!(t.target, Target::Bone(_)) { t.keys.retain(|k| (k.frame - frame).abs() > 1e-3); }
                    }
                    without_doc.tracks.retain(|t| !t.keys.is_empty());
                    let without = anim::evaluate(&without_doc, frame);
                    let mut deltas = vec![];
                    for (i, b) in d.bones.iter().enumerate() {
                        let (p, q) = (with.locals[i], without.locals[i]);
                        for (ch, dv) in [(Channel::X, p.x - q.x), (Channel::Y, p.y - q.y), (Channel::Rot, crate::geom::wrap_angle(p.rot - q.rot)), (Channel::Sx, p.sx - q.sx), (Channel::Sy, p.sy - q.sy)] {
                            if dv.abs() > 1e-4 { deltas.push(ActionDelta { target: Target::Bone(b.id), channel: ch, value: dv }); }
                        }
                    }
                    if deltas.is_empty() {
                        return Err("ما في وضعية جديدة بهذا الإطار: حرّك العظام أولاً ثم سجّل الحالة".into());
                    }
                    let n = deltas.len();
                    *d = without_doc;
                    let c = d.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                    c.actions.retain(|x| (x.at[0] - at[0]).abs() > 1e-3 || (x.at[1] - at[1]).abs() > 1e-3);
                    c.actions.push(CtlAction { at, deltas });
                    Ok(json!({"at": at, "channels": n}))
                })
            })(),
            "remove_action" => (|| {
                let id = u(a, "id")?;
                let idx = u(a, "index")? as usize;
                self.edit(|d| {
                    let c = d.controllers.iter_mut().find(|c| c.id == id).ok_or("وحدة التحكم غير موجودة")?;
                    if idx >= c.actions.len() { return Err("حالة غير موجودة".into()); }
                    c.actions.remove(idx);
                    Ok(Value::Null)
                })
            })(),
            "viewset_auto" => (|| {
                // ينشئ مجموعة اتجاهات من وسوم «view» على الطبقات + عصا الالتفاف
                let name = s(a, "name").unwrap_or_else(|| "الالتفاف".into());
                self.edit(|d| {
                    let mut views: Vec<View> = vec![];
                    for l in d.layers.iter() {
                        let Some(v) = &l.view else { continue };
                        let yaw = control::yaw_of(v);
                        match views.iter_mut().find(|x| &x.name == v) {
                            Some(x) => x.layers.push(l.id),
                            None => views.push(View { name: v.clone(), yaw, layers: vec![l.id], z: vec![] }),
                        }
                    }
                    if views.len() < 2 {
                        return Err("حدد اتجاه رسمتين على الأقل (أمام/جانب/خلف) من خصائص الطبقة".into());
                    }
                    let cid = d.alloc();
                    let n = d.controllers.len() as f32;
                    d.controllers.push(Controller { id: cid, name: format!("{name} 360°"), kind: "turn".into(), value: [0.0, 0.0],
                        ui: [0.12, 0.15 + (n % 5.0) * 0.15, 52.0], visible: true, locked: false, bindings: vec![], actions: vec![] });
                    let id = d.alloc();
                    d.view_sets.push(ViewSet { id, name, controller: Some(cid), views, blend: f(a, "blend").unwrap_or(20.0) });
                    Ok(json!({"id": id, "controller": cid}))
                })
            })(),
            "viewset_set_view" => (|| {
                let set = u(a, "set")?;
                let name = s(a, "name").ok_or("حقل ناقص: name")?;
                let yaw = f(a, "yaw")?;
                let layers = ids(a, "layers").unwrap_or_default();
                let z: Vec<(Id, f32)> = a.get("z").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|p| Some((p.get(0)?.as_u64()?, p.get(1)?.as_f64()? as f32))).collect()).unwrap_or_default();
                self.edit(|d| {
                    let vs = d.view_sets.iter_mut().find(|v| v.id == set).ok_or("مجموعة الاتجاهات غير موجودة")?;
                    match vs.views.iter_mut().find(|v| v.name == name) {
                        Some(v) => { v.yaw = yaw; v.layers = layers; v.z = z; }
                        None => vs.views.push(View { name, yaw, layers, z }),
                    }
                    Ok(Value::Null)
                })
            })(),
            "viewset_remove_view" => (|| {
                let set = u(a, "set")?;
                let name = s(a, "name").ok_or("حقل ناقص: name")?;
                self.edit(|d| {
                    let vs = d.view_sets.iter_mut().find(|v| v.id == set).ok_or("مجموعة الاتجاهات غير موجودة")?;
                    vs.views.retain(|v| v.name != name);
                    Ok(Value::Null)
                })
            })(),
            "view_sets" => (|| {
                let frame = f(a, "frame").unwrap_or(0.0);
                let pose = anim::evaluate(&self.doc, frame);
                Ok(json!(self.doc.view_sets.iter().map(|vs| {
                    let yaw = control::view_yaw(&self.doc, &pose, vs);
                    json!({"id": vs.id, "name": vs.name, "controller": vs.controller, "blend": vs.blend, "yaw": yaw,
                        "weights": control::view_weights(vs, yaw),
                        "views": vs.views,
                        "coverage": control::view_coverage(vs).into_iter().map(|(n, v, d)| json!({"direction": n, "nearest": v, "off": d, "missing": d > 30.0})).collect::<Vec<_>>()})
                }).collect::<Vec<_>>()))
            })(),
            "layer_order_key" => (|| {
                let layer = u(a, "layer")?;
                let frame = f(a, "frame").unwrap_or(0.0).max(0.0).round();
                let z = f(a, "z")?;
                self.exec(Command::SetKey { target: Target::Layer(layer), channel: Channel::Z, frame, value: z, interp: Interp::Step })
            })(),
            "presets" => Ok(json!(crate::presets::list().into_iter().map(|(k, v)| json!({"id": k, "name": v})).collect::<Vec<_>>())),
            "apply_preset" => (|| {
                let args = crate::presets::Args {
                    name: s(a, "name").ok_or("حقل ناقص: name")?,
                    from: f(a, "from").unwrap_or(0.0),
                    to: f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0),
                    cycle: f(a, "cycle").unwrap_or(0.0),
                    distance: f(a, "distance").unwrap_or(-1.0),
                    direction: f(a, "direction").unwrap_or(0.0),
                    across: a.get("across").and_then(|v| v.as_bool()).unwrap_or(false),
                    strength: f(a, "strength").unwrap_or(1.0),
                    turn: a.get("turn").and_then(|v| v.as_bool()).unwrap_or(false),
                    ease: s(a, "ease").unwrap_or_else(|| "linear".into()),
                    from_edge: a.get("from_edge").and_then(|v| v.as_bool()).unwrap_or(false),
                };
                let who = who(a).or_else(|| crate::cast::visible_angle(&self.doc, args.from));
                self.edit(|d| {
                    let before = d.clone();
                    let r = crate::cast::on(d, who.as_deref(), |d| crate::presets::apply(d, &args))?;
                    crate::presets::settle_ground_shadows(d, &before, args.from);
                    if !r.stairs.is_empty() { crate::presets::draw_stairs(d, &r.stairs); }
                    Ok(r)
                }).map(|r| serde_json::to_value(r).unwrap())
            })(),
            // فاحص التشوه قبل التصدير: أماكن الخطوط المشگوگة وإطاراتها
            "joints_scan" => crate::cast::bones_of(&self.doc, who(a).as_deref()).map(|o| serde_json::to_value(crate::joints::scan(&self.doc, o.as_ref())).unwrap()),
            "joints_fix" => (|| {
                let mut only = crate::cast::bones_of(&self.doc, who(a).as_deref())?;
                if let Ok(b) = u(a, "bone") { only = Some(std::collections::BTreeSet::from([b as Id])); }
                self.edit(|d| Ok(crate::joints::fix(d, only.as_ref()))).map(|r| serde_json::to_value(r).unwrap())
            })(),
            // رسمة ورق ← قص ومفاصل ← شخصية بعظام
            "drawing_scan" => (|| {
                let id = u(a, "asset")?; let img = crate::raster::decode_png(self.assets.get(&id).ok_or("الصورة غير موجودة")?).ok_or("ما گدرت أقرا الصورة")?;
                let c = crate::drawing::scan(&img)?; let png = crate::raster::encode_png(&c.img);
                let new = self.add_asset("رسمة مقصوصة", "image/png", c.img.w as u32, c.img.h as u32, png);
                Ok(json!({"asset": new, "width": c.img.w, "height": c.img.h, "sure": c.sure, "joints": crate::drawing::JOINTS.iter().zip(&c.joints).map(|(n, p)| json!({"name": n, "x": p.0, "y": p.1})).collect::<Vec<_>>()}))
            })(),
            "drawing_build" => (|| {
                let id = u(a, "asset")?; let img = crate::raster::decode_png(self.assets.get(&id).ok_or("الصورة غير موجودة")?).ok_or("ما گدرت أقرا الصورة")?;
                let j: Vec<(f32, f32)> = a.get("joints").and_then(|v| v.as_array()).ok_or("حقل ناقص: joints")?.iter().filter_map(|p| Some((p.get("x")?.as_f64()? as f32, p.get("y")?.as_f64()? as f32))).collect();
                let name = s(a, "name").unwrap_or_else(|| "رسمتي".into());
                self.edit(|d| crate::drawing::build(d, id, &img, &j, &name))
            })(),
            // رسم حي: عظام من المفاصل الي راجعها المستخدم
            "live_rig" => (|| {
                let mut j: std::collections::BTreeMap<String, (f32, f32)> = Default::default(); let mut put = |v: &Value| if let (Some(n), Some(x), Some(y)) = (v.get("name").and_then(|v| v.as_str()), v.get("x").and_then(|v| v.as_f64()), v.get("y").and_then(|v| v.as_f64())) { j.insert(n.into(), (x as f32, y as f32)); };
                match a.get("joints").and_then(|v| v.as_array()) { Some(v) => v.iter().for_each(&mut put), None => { let r: Value = self.doc.meta.get("live_draw").and_then(|m| serde_json::from_str(m).ok()).ok_or("المشروع مو من الرسم الحي")?; if let Some(v) = r["joints"].as_array() { v.iter().for_each(&mut put); } } }
                self.edit(|d| crate::live::rig::build(d, &j))
            })(),
            // المستخدم صحح نوع جزء (هذا كف مو قطعة): الاسم والمجموعة والربط يتبعون النوع
            "live_part" => (|| {
                let id = u(a, "layer")?; let part = s(a, "part").ok_or("حقل ناقص: part")?; let (name, group) = crate::live::parts::kind(&part).ok_or("نوع جزء ما نعرفه")?;
                self.edit(|d| { let l = d.layers.iter_mut().find(|l| l.id == id && l.kind == LayerKind::Draw).ok_or("الطبقة مو موجودة")?; l.part = Some(part.clone()); l.name = name.clone(); l.group = Some(group.into()); Ok(Value::Null) })
            })(),
            // لفّة 360 من رسمة أمام وجنب (وخلف)
            "turn_make" => (|| {
                let (fr, sd, bk) = (ids(a, "front").unwrap_or_default(), ids(a, "side").unwrap_or_default(), ids(a, "back").unwrap_or_default());
                let left = a.get("side_left").and_then(|v| v.as_bool()).unwrap_or(false);
                self.edit(|d| crate::turnaround::build(d, &fr, &sd, &bk, left))
            })(),
            "turn_spin" => (|| {
                let c = u(a, "id")?; let fr = f(a, "frame").unwrap_or(0.0); let secs = f(a, "secs").unwrap_or(3.0).clamp(0.2, 60.0);
                let (x, y) = (f(a, "from").unwrap_or(0.0), f(a, "to").unwrap_or(360.0));
                self.edit(|d| { let n = secs * d.fps as f32; crate::turnaround::spin(d, c, fr, n, x, y).map(|_| Value::Null) })
            })(),
            "check_distortion" => {
                let step = u(a, "step").ok().map(|v| v as u32).unwrap_or((self.doc.fps / 6).max(self.doc.frames / 240).max(1));
                Ok(serde_json::to_value(crate::check::distortion(&self.doc, step, (u(a, "from").unwrap_or(0) as u32, u(a, "to").map(|v| v as u32).unwrap_or(u32::MAX)))).unwrap())
            }
            // تعابير الوجه: أي أجزاء تشتغل بهالشخصية، وتعبير بضغطة، ورمش تلقائي
            "face" => (|| {
                let f = crate::face::read(&self.doc, a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32);
                Ok(json!({"parts": crate::face::parts(&f), "mouths": f.mouths.iter().map(|l| l.iter().map(|x| [x.1.open, x.1.wide, x.1.curve]).collect::<Vec<_>>()).collect::<Vec<_>>(), "moods": crate::face::moods().iter().map(|m| json!({"id": m.0, "name": m.1})).collect::<Vec<_>>()}))
            })(),
            "express" => (|| {
                let args: crate::face::MoodArgs = serde_json::from_value(a.clone()).map_err(|e| format!("تعبير غير صالح: {e}"))?;
                let who = who(a).or_else(|| crate::cast::visible_angle(&self.doc, args.from));
                self.edit(|d| crate::cast::on(d, who.as_deref(), |d| crate::face::express(d, &args))).map(|p| json!({"parts": p}))
            })(),
            // العيون تتابع هدف (نقطة تنسحب، أو عظمة موجودة)
            "look_at" => (|| {
                let args: crate::gaze::LookArgs = serde_json::from_value(a.clone()).map_err(|e| format!("نظرة غير صالحة: {e}"))?;
                let who = who(a);
                self.edit(|d| { let b = crate::cast::bones_of(d, who.as_deref())?; crate::gaze::look(d, &args, b.as_ref()) }).map(|(t, n)| json!({"target": t, "eyes": n}))
            })(),
            // الأداء الحي: start يجهز الشخصية، frame يحركها هاللحظة، stop يرجعها، write يكتب المفاتيح
            // `slot`: ممثل ثاني قدام نفس الكاميرا يحرك شخصية ثانية (0 يبدي من جديد)
            "perform_start" => (|| {
                let on = |k: &str| a.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
                let slot = f(a, "slot").unwrap_or(0.0) as usize;
                if slot > self.performers.len() || slot > 3 { return Err("ابدي الممثل الأول قبل".into()); }
                let p = crate::perform::puppet_of(&self.doc, who(a).as_deref(), f(a, "frame").unwrap_or(0.0), on("body"), a.get("only").and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok()).as_deref())?;
                let parts = p.parts();
                let (all, head) = crate::perform::focus(&self.doc, who(a).as_deref(), f(a, "frame").unwrap_or(0.0));
                self.performers.truncate(slot);
                self.performers.push(crate::perform::Performer::new(p));
                Ok(json!({"parts": parts, "bounds": all, "head": head}))
            })(),
            "perform_frame" => (|| {
                let raw: crate::perform::Raw = serde_json::from_value(a.clone()).map_err(|e| format!("قراءة غير صالحة: {e}"))?;
                if !raw.t.is_finite() { return Err("قراءة بلا وقت".into()); }
                let raw = raw.clean();
                // الأداء ينحسب فوق الخط الزمني، مو فوق أداء اللحظة الي قبلها وإلا يتراكم
                self.doc.live = None;
                let slot = f(a, "slot").unwrap_or(0.0) as usize;
                let p = self.performers.get_mut(slot).ok_or("ابدي الأداء أول")?;
                if a.get("neutral").and_then(|v| v.as_bool()).unwrap_or(false) { p.neutral(&raw); }
                if let Ok(g) = f(a, "gain") { p.gain = g.clamp(0.3, 2.5); }
                let live = p.step(&self.doc, f(a, "frame").unwrap_or(0.0), &raw);
                // `glide`: العرض يمشي من الي مبيّن هسه للجديد (الكاميرا البطيئة ما تبين تقطيع)
                let glide = a.get("glide").and_then(|v| v.as_bool()).unwrap_or(false);
                let from = p.goal.take().filter(|_| glide).map(|(_, now, _)| now).unwrap_or_else(|| live.clone());
                p.goal = Some((from.clone(), from, live));
                let act = serde_json::to_value(p.act).unwrap();
                self.show_live(raw.t);
                Ok(act)
            })(),
            "perform_glide" => (|| {
                if self.performers.is_empty() { return Err("ابدي الأداء أول".into()); }
                let u = f(a, "u")?;
                for p in &mut self.performers {
                    let jump = p.puppet.mouth_dials();
                    if let Some((a0, now, b)) = p.goal.as_mut() { *now = crate::perform::blend(a0, b, u, &jump); }
                }
                let t = f(a, "t").unwrap_or_else(|_| self.doc.live.as_ref().map_or(0.0, |l| l.t));
                self.show_live(t);
                Ok(Value::Null)
            })(),
            "perform_stop" => { self.performers.clear(); if self.doc.live.take().is_some() { self.revision += 1; } Ok(Value::Null) }
            "perform_write" => (|| {
                let args: crate::perform::WriteArgs = serde_json::from_value(a.clone()).map_err(|e| format!("تسجيل غير صالح: {e}"))?;
                self.performers.clear();
                self.doc.live = None;
                let who = who(a);
                self.edit(|d| crate::perform::write(d, &args, who.as_deref())).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "dances" => Ok(json!(crate::acting::DANCES.iter().map(|s| json!({"id": s.0, "name": s.1})).collect::<Vec<_>>())),
            // مصفوفة الكاميرا بالإطار: صورة النقاط (0,0) و(1,0) و(0,1) — الواجهة تحط العظام واللمس ويا المشهد
            "camera_matrix" => (|| {
                let frame = f(a, "frame")?;
                let ctx = crate::render::frame_ctx(&self.doc, frame);
                let cam = crate::fx::camera_at(&self.doc, &ctx.pose, frame);
                let m = crate::fx::view_matrix(&self.doc, cam, 1.0).unwrap_or_default();
                let ((x0, y0), (x1, y1), (x2, y2)) = (m.apply(0.0, 0.0), m.apply(1.0, 0.0), m.apply(0.0, 1.0));
                Ok(json!([x0, y0, x1, y1, x2, y2]))
            })(),
            "camera_moves" => Ok(json!(crate::stage::MOVES.iter().map(|s| json!({"id": s.0, "name": s.1})).collect::<Vec<_>>())),
            "motor" => (|| { let bone = u(a, "bone")?; let turns = f(a, "turns").unwrap_or(1.0).clamp(-200.0, 200.0); self.edit(|d| crate::moho_extras::motor(d, bone, turns)).map(|_| json!({})) })(),
            "sound_drive" => (|| {
                let bone = u(a, "bone")?;
                let channel: Channel = serde_json::from_value(a.get("channel").cloned().unwrap_or(json!("rot"))).map_err(|e| e.to_string())?;
                let amps: Vec<f32> = serde_json::from_value(a.get("amps").cloned().ok_or("amps مطلوب")?).map_err(|e| e.to_string())?;
                if amps.len() > 100_000 { return Err("الصوت طويل كلش".into()); }
                let start = f(a, "start").unwrap_or(0.0).max(0.0);
                let amount = f(a, "amount").unwrap_or(0.3).clamp(-1000.0, 1000.0);
                self.edit(|d| crate::moho_extras::drive(d, bone, channel, &amps, start, amount)).map(|n| json!({"keys": n}))
            })(),
            "cycle_relative" => (|| {
                let on = a.get("on").and_then(|v| v.as_bool()).unwrap_or(true);
                let targets = self.doc.cycles.clone();
                if on && targets.is_empty() { return Err("فعّل التكرار أول".into()); }
                self.edit(|d| { for t in targets { crate::moho_extras::set_relative(d, t, on); } Ok(()) }).map(|_| json!({}))
            })(),
            "layer_flags" => Ok(json!(crate::moho_extras::layer_flags(&self.doc).get(&a.get("layer").and_then(|v| v.as_u64()).unwrap_or(0)).copied().unwrap_or_default())),
            "layer_flag_set" => (|| {
                let layer = u(a, "layer")?;
                let mut fl = crate::moho_extras::layer_flags(&self.doc).get(&layer).copied().unwrap_or_default();
                if let Some(v) = a.get("offset").and_then(|v| v.as_f64()) { fl.offset = (v as f32).clamp(-600.0, 600.0).round(); }
                if let Some(v) = a.get("no_camera").and_then(|v| v.as_bool()) { fl.no_camera = v; }
                self.edit(|d| { crate::moho_extras::set_layer_flag(d, layer, fl); Ok(()) }).map(|_| json!({}))
            })(),
            "comp_list" => Ok(json!(crate::moho_extras::comps(&self.doc).iter().map(|c| c.name.clone()).collect::<Vec<_>>())),
            "comp_save" => { let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(); self.edit(|d| { crate::moho_extras::comp_save(d, &name); Ok(()) }).map(|_| json!({})) }
            "comp_apply" => (|| { let i = u(a, "index")? as usize; self.edit(|d| crate::moho_extras::comp_apply(d, i)).map(|_| json!({})) })(),
            "comp_delete" => (|| { let i = u(a, "index")? as usize; self.edit(|d| { crate::moho_extras::comp_delete(d, i); Ok(()) }).map(|_| json!({})) })(),
            "bone_flags" => Ok(json!(crate::moho_extras::bone_flags(&self.doc))),
            "bone_flag_set" => (|| {
                let bone = u(a, "bone")?;
                let mut fl = crate::moho_extras::bone_flags(&self.doc);
                for (key, set) in [("shy", &mut fl.shy), ("no_ik", &mut fl.no_ik)] {
                    if let Some(on) = a.get(key).and_then(|v| v.as_bool()) { if on { set.insert(bone); } else { set.remove(&bone); } }
                }
                self.edit(|d| { crate::moho_extras::set_bone_flags(d, &fl); Ok(()) }).map(|_| json!({}))
            })(),
            "hide_edge" | "join_strokes" | "along_path" | "sketch_lines" | "simplify_lines" => self.line_tool(method, a),
            "toon_image" => (|| {
                let src = u(a, "layer")?;
                let levels = a.get("levels").and_then(|v| v.as_u64()).unwrap_or(6) as u32;
                let edge = f(a, "edge").unwrap_or(0.5);
                let l = self.doc.layer(src).ok_or("الطبقة غير موجودة")?.clone();
                let mut img = l.image.clone().ok_or("اختار طبقة صورة")?;
                let rgba = self.assets.get(&img.asset).and_then(|b| crate::import::raster::decode_any(b).ok()).ok_or("ما كدرت أقرا الصورة")?;
                if rgba.w as u64 * rgba.h as u64 > 4_000_000 { return Err("الصورة كبيرة: صغرها لأقل من 4 ميگابكسل".into()); }
                let out = crate::moho_extras::toon(&rgba, levels, edge);
                let (w, h) = (out.w, out.h);
                img.asset = self.add_asset(&format!("{} (كرتون)", l.name), "image/png", w, h, crate::raster::encode_png(&out));
                let mut nl = l.clone();
                nl.image = Some(img);
                self.exec(Command::ReplaceLayer { layer: nl })?;
                Ok(json!({"layer": src}))
            })(),
            "pal_list" => Ok(json!(crate::studio_tools::swatches(&self.doc))),
            "pal_auto" => self.edit(|d| Ok(crate::studio_tools::auto(d, a.get("limit").and_then(|v| v.as_u64()).unwrap_or(48) as usize))).map(|n| json!({"added": n})),
            "pal_add" => (|| {
                let color = u(a, "color")? as u32;
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                self.edit(|d| Ok(crate::studio_tools::add(d, &name, color))).map(|id| json!({"id": id}))
            })(),
            "pal_set" => (|| { let (id, color) = (u(a, "id")? as u32, u(a, "color")? as u32); self.edit(|d| crate::studio_tools::set(d, id, color)).map(|n| json!({"shapes": n})) })(),
            "pal_rename" => (|| { let id = u(a, "id")? as u32; let name = a.get("name").and_then(|v| v.as_str()).ok_or("الاسم ناقص")?.to_string(); self.edit(|d| crate::studio_tools::rename(d, id, &name)).map(|_| json!({})) })(),
            "pal_delete" => (|| { let id = u(a, "id")? as u32; self.edit(|d| { crate::studio_tools::remove(d, id); Ok(()) }).map(|_| json!({})) })(),
            "pal_apply" => (|| {
                let id = u(a, "id")? as u32;
                let sel: std::collections::BTreeSet<Id> = ids(a, "ids").ok_or("حدد خطوط أول")?.into_iter().collect();
                let fill = a.get("target").and_then(|v| v.as_str()) == Some("fill");
                self.edit(|d| crate::studio_tools::apply(d, id, &sel, fill)).map(|n| json!({"shapes": n}))
            })(),
            "drawing_clean" => (|| {
                let scope = a.get("scope").and_then(|v| v.as_str()).unwrap_or("frame").to_string();
                let num = |k: &str, d: f32| f(a, k).unwrap_or(d).clamp(0.0, 200.0);
                let k = crate::studio_tools::Clean { dust: num("dust", 4.0), hair: num("hair", 14.0), gap: num("gap", 8.0) };
                let layer = a.get("layer").and_then(|v| v.as_u64());
                let frame = f(a, "frame").unwrap_or(0.0).max(0.0).round() as u32;
                if scope != "all" && layer.and_then(|l| self.doc.layer(l)).is_none() { return Err("اختار طبقة رسم".into()); }
                let mut out = crate::studio_tools::Cleaned::default();
                self.edit(|d| {
                    let locked = crate::studio_tools::frozen(d);
                    for l in d.layers.iter_mut().filter(|l| !l.locked && l.kind == LayerKind::Draw && (scope == "all" || Some(l.id) == layer)) {
                        let now = if scope == "frame" { Document::cell_index_at(l, frame) } else { None };
                        for (i, c) in l.cells.iter_mut().enumerate() {
                            if scope == "frame" && Some(i) != now { continue; }
                            crate::studio_tools::clean_strokes(&mut c.strokes, k, &locked, &mut out);
                        }
                    }
                    Ok(())
                })?;
                Ok(serde_json::to_value(&out).unwrap())
            })(),
            "scan_clean" => (|| {
                let src = u(a, "layer")?;
                let level = f(a, "level").unwrap_or(0.35).clamp(0.0, 1.0);
                let dark = a.get("dark").and_then(|v| v.as_bool()).unwrap_or(false);
                let speck = f(a, "speck").unwrap_or(12.0).clamp(0.0, 400.0) as usize;
                let l = self.doc.layer(src).ok_or("الطبقة غير موجودة")?.clone();
                let mut img = l.image.clone().ok_or("اختار طبقة صورة (الرسم الممسوح)")?;
                let rgba = self.assets.get(&img.asset).and_then(|b| crate::import::raster::decode_any(b).ok()).ok_or("ما كدرت أقرا الصورة")?;
                let out = crate::studio_tools::clean_scan(&rgba, level, dark, speck);
                let (w, h) = (out.w, out.h);
                img.asset = self.add_asset(&format!("{} (قلم)", l.name), "image/png", w, h, crate::raster::encode_png(&out));
                let mut nl = l.clone();
                nl.id = self.doc.alloc();
                nl.name = format!("{} (قلم)", l.name);
                nl.image = Some(img);
                let mut old = l.clone();
                old.visible = false;
                let index = self.doc.layer_index(src).map(|i| i + 1).unwrap_or(self.doc.layers.len());
                let id = nl.id;
                self.exec(Command::Batch { cmds: vec![Command::ReplaceLayer { layer: old }, Command::InsertLayer { index, layer: nl }] })?;
                Ok(json!({"layer": id}))
            })(),
            "palette" => crate::wardrobe::palette(&self.doc, who(a).as_deref()).map(|v| json!(v)),
            "swap_color" => (|| {
                let c = |k: &str| a.get(k).and_then(|v| v.as_u64()).map(|v| v as u32 | 0xFF000000).ok_or("اللون ناقص".to_string());
                let (x, y) = (c("from")?, c("to")?); let w = who(a);
                self.edit(|d| crate::wardrobe::swap(d, w.as_deref(), x, y)).map(|n| json!({"shapes": n}))
            })(),
            "outfits" => Ok(json!(self.library("outfits").iter().map(|o| json!({"name": o["name"], "colors": o["colors"]})).collect::<Vec<_>>())),
            "outfit_save" => (|| {
                let mut v = self.library("outfits");
                let name = a.get("name").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()).map(String::from).unwrap_or_else(|| format!("طقم {}", v.len() + 1));
                let o = crate::wardrobe::save(&self.doc, who(a).as_deref(), &name)?;
                v.push(serde_json::to_value(o).unwrap()); self.set_library("outfits", &v);
                Ok(json!(v.len() - 1))
            })(),
            "outfit_wear" => (|| {
                let v = self.library("outfits");
                let o: crate::wardrobe::Outfit = v.get(f(a, "index")? as usize).and_then(|o| serde_json::from_value(o.clone()).ok()).ok_or("الطقم غير موجود")?;
                self.edit(|d| crate::wardrobe::wear(d, &o)).map(|n| json!({"shapes": n}))
            })(),
            "outfit_delete" => (|| {
                let mut v = self.library("outfits"); let i = f(a, "index")? as usize;
                if i >= v.len() { return Err("الطقم غير موجود".into()); }
                v.remove(i); self.set_library("outfits", &v); Ok(json!({}))
            })(),
            "sounds" => Ok(json!(crate::sfx::SOUNDS.iter().map(|s| json!({"id": s.0, "name": s.1, "group": s.2})).collect::<Vec<_>>())),
            "add_sound" => (|| {
                let id = a.get("sound").and_then(|v| v.as_str()).unwrap_or("");
                let name = crate::sfx::SOUNDS.iter().find(|s| s.0 == id).ok_or("الصوت غير موجود بالمخزن")?.1;
                let pcm = crate::sfx::sound(id, f(a, "seed").unwrap_or(1.0) as u32).ok_or("الصوت غير موجود بالمخزن")?;
                self.put_sound(name, &pcm, f(a, "start").unwrap_or(0.0), f(a, "volume").unwrap_or(1.0))
            })(),
            "steps" => (|| {
                let (from, to) = (f(a, "from").unwrap_or(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0));
                let t = crate::cast::with(&self.doc, who(a).as_deref(), |d| crate::sfx::touches(d, from, to))?;
                Ok(json!(t))
            })(),
            "add_steps" => (|| {
                let (from, to) = (f(a, "from").unwrap_or(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0));
                let kind = a.get("surface").and_then(|v| v.as_str()).unwrap_or("step_wood").to_string();
                let t = crate::cast::with(&self.doc, who(a).as_deref(), |d| crate::sfx::touches(d, from, to))?;
                let pcm = crate::sfx::steps(&t, self.doc.fps.max(1) as f32, from, &kind).ok_or("ما لگيت قدم تنرفع وتلمس الأرض بهالمدة. حرّك الشخصية أول")?;
                let id = self.put_sound("صوت الخطوات", &pcm, from, f(a, "volume").unwrap_or(1.0))?;
                Ok(json!({"clip": id, "steps": t.len(), "frames": t.iter().map(|x| x.frame).collect::<Vec<_>>()}))
            })(),
            "auto_depth" => { let fr = f(a, "frame").unwrap_or(0.0); self.edit(|d| crate::stage::auto_depth(d, fr)).map(|v| json!(v)) }
            // للمخزن: يبقي شخصية وحدة بعظامها وحركتها، وكل شي غيرها ينمسح من الملف
            "keep_character" => (|| {
                let w = who(a);
                self.edit(|d| {
                    crate::stage::isolate(d, w.as_deref())?;
                    let keep: std::collections::HashSet<Id> = crate::stage::character_layers(d, w.as_deref())?;
                    d.layers.retain(|l| keep.contains(&l.id));
                    crate::compose::prune(d);
                    d.audio.clear();
                    for k in ["outfits", "moho_rig", "composed_from"] { d.meta.remove(k); }
                    Ok(())
                })?;
                if let Some(n) = s(a, "name") { self.doc.name = n; }
                let used: std::collections::HashSet<Id> = self.doc.layers.iter().filter_map(|l| l.image.as_ref().map(|i| i.asset)).collect();
                self.doc.assets.retain(|x| used.contains(&x.id));
                Ok(json!({"layers": self.doc.layers.len(), "bones": self.doc.bones.len()}))
            })(),
            // النقل الحي: طبقات الشخصية الأصل وحدودها، والنسخ كلها تنرسم من نفس الهيكل
            "stage_cast" => (|| {
                let ids = crate::stage::character_layers(&self.doc, who(a).as_deref())?;
                let v = crate::render::draw_cast(&self.doc, f(a, "frame").unwrap_or(0.0), &ids);
                let mut ids: Vec<Id> = ids.into_iter().collect(); ids.sort_unstable();
                Ok(json!({"layers": ids, "bounds": crate::render::list_bounds(&v)}))
            })(),
            "isolate" => { let w = who(a); self.edit(|d| crate::stage::isolate(d, w.as_deref())).map(|n| json!({"hidden": n})) }
            "camera_shot" => (|| {
                let args: crate::stage::ShotArgs = serde_json::from_value(a.clone()).map_err(|e| format!("لقطة غير صالحة: {e}"))?;
                self.edit(|d| crate::stage::shot(d, &args)).map(|_| json!({}))
            })(),
            "hold" => (|| {
                let args: crate::stage::HoldArgs = serde_json::from_value(a.clone()).map_err(|e| format!("مسك غير صالح: {e}"))?;
                self.edit(|d| crate::stage::hold(d, &args)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "talk" => (|| {
                let args: crate::stage::TalkArgs = serde_json::from_value(a.clone()).map_err(|e| format!("حوار غير صالح: {e}"))?;
                self.edit(|d| crate::stage::talk(d, &args)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "subtitles" => (|| {
                let lines: Vec<crate::stage::Line> = serde_json::from_value(a.get("lines").cloned().unwrap_or(json!([]))).map_err(|e| format!("ترجمة غير صالحة: {e}"))?;
                let hot = a.get("color").and_then(|v| v.as_u64()).unwrap_or(0xFFFFD23F) as u32;
                self.edit(|d| crate::stage::subtitles(d, &lines, f(a, "size").unwrap_or(0.0), f(a, "y").unwrap_or(0.93), hot)).map(|l| json!({"layer": l}))
            })(),
            "crowd" => (|| {
                let args: crate::stage::CrowdArgs = serde_json::from_value(a.clone()).map_err(|e| format!("جمهور غير صالح: {e}"))?;
                let (d, files, n) = crate::stage::crowd(&self.doc, &self.assets, &args)?;
                for (k, v) in files { self.assets.entry(k).or_insert(v); }
                self.commit_doc(d)?;
                Ok(json!({"count": n}))
            })(),
            "wind_sway" => (|| {
                let layer = u(a, "layer")?;
                let frame = f(a, "frame").unwrap_or(0.0);
                let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                let image = l.image.is_some();
                let b = if image {
                    let img = l.image.as_ref().unwrap(); let r = img.regions.get(img.region as usize).copied().ok_or("الصورة بلا منطقة")?;
                    let m = crate::render::image_matrix(&self.doc, &crate::render::frame_ctx(&self.doc, -1.0), l, img, r);
                    let c = [m.apply(0.0, 0.0), m.apply(r[2], 0.0), m.apply(0.0, r[3]), m.apply(r[2], r[3])];
                    (c.iter().map(|p| p.0).fold(f32::MAX, f32::min), c.iter().map(|p| p.1).fold(f32::MAX, f32::min), c.iter().map(|p| p.0).fold(f32::MIN, f32::max), c.iter().map(|p| p.1).fold(f32::MIN, f32::max))
                } else { crate::render::strokes_bbox(&self.doc, frame, layer, &[]).ok_or("الطبقة فارغة")? };
                let hold = a.get("hold").and_then(|v| v.as_str()).unwrap_or("bottom").to_string();
                let parts = a.get("parts").and_then(|v| v.as_u64()).unwrap_or(4) as usize;
                let mut d = self.doc.clone();
                let ids = crate::acting::sway_bones(&mut d, layer, [b.0, b.1, b.2, b.3], &hold, parts)?;
                if !d.fx.iter().any(|x| matches!(x, crate::fx::Fx::Wind { .. })) {
                    let id = d.next_id; d.next_id += 1;
                    d.fx.push(crate::fx::Fx::Wind { id, angle: 0.0, force: 1.0, gust: 0.5, range: [0.0; 2] });
                }
                if image {
                    let old = std::mem::replace(&mut self.doc, d);
                    let r = self.mesh_grid(layer, 8, 10, Some(&ids));
                    d = std::mem::replace(&mut self.doc, old);
                    *d.layer_mut(layer).unwrap() = r?;
                } else { weights::auto(&mut d, layer, Some(&ids))?; }
                self.commit_doc(d)?;
                Ok(json!({"bones": ids}))
            })(),
            "gait_legs" => crate::cast::with(&self.doc, who(a).as_deref(), |d| {
                let l = crate::gait::limbs_of(d);
                json!(l.iter().map(|x| json!({"bones": x.chain.iter().map(|&i| d.bones[i].name.clone()).collect::<Vec<_>>(), "length": x.len})).collect::<Vec<_>>())
            }),
            "gait" => (|| {
                let args: crate::gait::GaitArgs = serde_json::from_value(a.clone()).map_err(|e| format!("مشية غير صالحة: {e}"))?;
                let who = who(a);
                self.edit(|d| crate::cast::on(d, who.as_deref(), |d| crate::gait::gait(d, &args))).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "beats" => (|| {
                let rate = f(a, "rate").unwrap_or(22050.0) as u32;
                let pcm: Vec<f32> = serde_json::from_value(a.get("pcm").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                crate::acting::beats(&pcm, rate).map(|b| serde_json::to_value(b).unwrap()).ok_or_else(|| "ما لگيت إيقاع واضح بهالصوت (لازم أكثر من ٣ ثواني)".into())
            })(),
            "dance" => (|| {
                let args: crate::acting::DanceArgs = serde_json::from_value(a.clone()).map_err(|e| format!("رقصة غير صالحة: {e}"))?;
                let who = who(a);
                self.edit(|d| crate::acting::dance(d, who.as_deref(), &args)).map(|k| json!({"keys": k}))
            })(),
            "walk_styles" => Ok(json!(crate::kit::STYLES.iter().map(|s| json!({"id": s.0, "name": s.1})).collect::<Vec<_>>())),
            "walk_style" => (|| {
                let style = s(a, "style").ok_or("الأسلوب ناقص")?; let w = who(a);
                let (from, to) = (f(a, "from").unwrap_or(0.0).max(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0));
                self.edit(|d| crate::kit::style(d, w.as_deref(), &style, from, to)).map(|end| json!({"to": end}))
            })(),
            "hand_shapes" => Ok(json!(crate::kit::HANDS.iter().map(|s| json!({"id": s.0, "name": s.1})).collect::<Vec<_>>())),
            "hand_shape" => (|| {
                let (shape, side) = (s(a, "shape").ok_or("الشكل ناقص")?, s(a, "side").unwrap_or_else(|| "both".into())); let w = who(a);
                let from = f(a, "from").unwrap_or(0.0);
                self.edit(|d| crate::kit::hand(d, w.as_deref(), &side, &shape, from)).map(|n| json!({"fingers": n}))
            })(),
            "stances" => Ok(json!(crate::kit::STANCES.iter().map(|s| json!({"id": s.0, "name": s.1})).collect::<Vec<_>>())),
            "stance" => (|| {
                let kind = s(a, "kind").ok_or("الوضعية ناقصة")?; let w = who(a);
                let (from, secs) = (f(a, "from").unwrap_or(0.0), f(a, "seconds").unwrap_or(0.8));
                let chair = a.get("chair").and_then(|v| v.as_bool()).unwrap_or(false);
                let face = f(a, "face").ok();
                self.edit(|d| crate::kit::stance(d, w.as_deref(), &kind, from, secs, chair, face)).map(|n| json!({"keys": n}))
            })(),
            "collide" => (|| {
                let w = who(a); let things = ids(a, "layers").unwrap_or_default();
                let (from, to) = (f(a, "from").unwrap_or(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0));
                self.edit(|d| crate::kit::collide(d, w.as_deref(), from, to, &things)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "blend_motion" => (|| {
                let w = who(a); let (at, n) = (f(a, "at")?, f(a, "frames").unwrap_or(self.doc.fps as f32 * 0.35));
                self.edit(|d| crate::kit::blend(d, w.as_deref(), at, n)).map(|k| json!({"keys": k}))
            })(),
            "face_set" => (|| {
                let w = who(a); let frame = f(a, "frame").unwrap_or(0.0);
                let flag = |k: &str| a.get(k).and_then(|v| v.as_bool()).unwrap_or(true);
                let at = match (f(a, "x"), f(a, "y"), f(a, "w")) { (Ok(x), Ok(y), Ok(wd)) => Some((x, y, wd)), _ => None };
                let (m, e) = (flag("mouth"), flag("eyes"));
                self.edit(|d| crate::kit::face_set(d, w.as_deref(), frame, m, e, at)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "motion_copy" => crate::acting::copy_motion(&self.doc, who(a).as_deref(), f(a, "from").unwrap_or(0.0).max(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0)).map(|m| serde_json::to_value(m).unwrap()),
            "motion_paste" => (|| {
                let m: crate::acting::Motion = serde_json::from_value(a.get("motion").cloned().ok_or("ماكو حركة")?).map_err(|e| format!("حركة غير صالحة: {e}"))?;
                let who = who(a); let at = f(a, "from").unwrap_or(0.0);
                let m = crate::acting::adjust(&m, a.get("mirror").and_then(|v| v.as_bool()).unwrap_or(false), f(a, "amount").unwrap_or(1.0));
                self.edit(|d| crate::acting::paste_motion(d, who.as_deref(), &m, at)).map(|k| json!({"keys": k}))
            })(),
            "meet" => (|| {
                let args: crate::acting::MeetArgs = serde_json::from_value(a.clone()).map_err(|e| format!("مشهد غير صالح: {e}"))?;
                self.edit(|d| crate::acting::meet(d, &args)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "eyes" => (|| {
                let b = crate::cast::bones_of(&self.doc, who(a).as_deref())?;
                Ok(serde_json::to_value(crate::gaze::find(&self.doc, f(a, "frame").unwrap_or(0.0), b.as_ref())).unwrap())
            })(),
            "auto_blink" => (|| {
                let (from, to) = (f(a, "from").unwrap_or(0.0).max(0.0), f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0));
                let who = who(a).or_else(|| crate::cast::visible_angle(&self.doc, from));
                let seed = a.get("seed").and_then(|v| v.as_u64()).unwrap_or(7) as u32;
                let breath = a.get("breathe").and_then(|v| v.as_bool()).unwrap_or(false);
                self.edit(|d| crate::cast::on(d, who.as_deref(), |d| {
                    let n = crate::face::blinks(d, from, to, seed);
                    let b = if breath { crate::presets::breathe(d, from, to) } else { 0 };
                    if n + b == 0 { Err("ماكو عين ترمش ولا جسم ساكت بهالشخصية، أو المدة قصيرة".into()) } else { Ok((n, b)) }
                })).map(|(n, b)| json!({"blinks": n, "breath": b}))
            })(),
            "pose_to" => (|| {
                let args: crate::presets::PoseArgs = serde_json::from_value(a.clone()).map_err(|e| format!("وضعية غير صالحة: {e}"))?;
                let who = who(a);
                self.edit(|d| crate::cast::on(d, who.as_deref(), |d| crate::presets::pose(d, &args))).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "lock_feet" => (|| {
                let from = a.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let to = a.get("to").and_then(|v| v.as_u64()).map_or(u32::MAX, |v| v as u32);
                self.edit(|d| crate::foot_lock::apply(d, from, to)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "bone_groups" => Ok(json!(crate::limbs::groups(&self.doc))),
            "limb_template" => (|| {
                let parent = a.get("bone").and_then(|v| v.as_u64()).ok_or("حدد عظمة الساعد أو الساق أول")?;
                let kind = a.get("kind").and_then(|v| v.as_str()).unwrap_or("hand").to_string();
                self.edit(|d| crate::limbs::add(d, parent, &kind)).map(|r| serde_json::to_value(r).unwrap())
            })(),
            "foot_points" => {
                // نقاط القدمين المرسومة وموقع الجذر بكل إطار مطلوب (لفحص الانزلاق)
                let fr: Vec<f32> = a.get("frames").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                Ok(json!(fr.iter().map(|&f| {
                    let c = crate::render::frame_ctx(&self.doc, f);
                    let root = self.doc.bones.iter().position(|b| b.parent.is_none()).map(|i| [c.world[i].tx, c.world[i].ty]);
                    json!({"frame": f, "feet": crate::presets::foot_points(&self.doc, &c.world), "root": root})
                }).collect::<Vec<_>>()))
            }
            "char_bounds" => {
                let fr: Vec<f32> = a.get("frames").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                Ok(json!(fr.iter().map(|&f| crate::presets::char_bounds(&self.doc, f)).collect::<Vec<_>>()))
            }
            "facing" => crate::cast::facing(&self.doc, who(a).as_deref()).map(|f| json!(f)),
            // ذكاء الشخصية للوكلاء: تحليل كامل للهيكل، وفحص الحركة بالأرقام
            "character_profile" => Ok(crate::intel::profile(&self.doc)),
            "motion_check" => (|| {
                let e = crate::intel::Expect {
                    from: f(a, "from").unwrap_or(0.0),
                    to: f(a, "to").unwrap_or(self.doc.frames as f32 - 1.0),
                    travel: f(a, "travel").unwrap_or(0.0),
                    reach_edge: a.get("reach_edge").and_then(|v| v.as_bool()).unwrap_or(false),
                    bones: a.get("bones").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default(),
                    seconds: f(a, "seconds").unwrap_or(0.0),
                    gait: a.get("gait").and_then(|v| v.as_bool()).unwrap_or(false),
                    samples: f(a, "samples").unwrap_or(5.0).clamp(1.0, 200.0) as usize,
                };
                Ok(crate::intel::motion_check(&self.doc, &e))
            })(),
            "reframe" => Ok(json!(crate::stage::reframe(&self.doc, f(a, "width").unwrap_or(9.0), f(a, "height").unwrap_or(16.0), who(a).as_deref()))),
            "characters" => Ok(crate::cast::list(&self.doc)),
            "bone_roles" => crate::cast::roles(&self.doc, who(a).as_deref()).map(|r| json!(r.into_iter().map(|(n, r)| json!({"name": n, "role": r})).collect::<Vec<_>>())),
            "draw_order" => (|| {
                let frame = f(a, "frame").unwrap_or(0.0);
                let pose = anim::evaluate(&self.doc, frame);
                Ok(json!(crate::render::draw_order(&pose).into_iter().map(|i| self.doc.layers[i].id).collect::<Vec<_>>()))
            })(),
            _ => return None,
        })
    }

    /// شجرة الهيكل: العظام بتسلسلها + الطبقات المرتبطة بكل عظمة، وتأثير العظام على كل طبقة.
    pub fn skeleton_tree(&self) -> Value {
        let d = &self.doc;
        use std::collections::{BTreeMap, BTreeSet, HashMap};
        let influence: HashMap<Id, BTreeSet<Id>> = d.layers.iter().filter_map(|l| {
            let mut set: BTreeSet<Id> = l.bone.into_iter().collect();
            let mut last = [0; 2];
            for k in l.cells.iter().flat_map(|c| c.strokes.iter()).filter_map(|s| s.skin.as_ref()) {
                for w in k {
                    // النقاط المتجاورة أغلبها على نفس العظام: ما نعيد إضافتها
                    for (b, _) in w.pairs() { if !last.contains(&b) { set.insert(b); last = [last[1], b]; } }
                }
            }
            (!set.is_empty()).then_some((l.id, set))
        }).collect();
        let mut bone_layers: HashMap<Id, BTreeSet<Id>> = HashMap::new();
        for (l, bs) in &influence { for b in bs { bone_layers.entry(*b).or_default().insert(*l); } }
        let mut kids: BTreeMap<Option<Id>, Vec<Id>> = BTreeMap::new();
        for b in &d.bones { kids.entry(b.parent).or_default().push(b.id); }
        // ترتيب شجري (عمق أولاً)
        let mut order: Vec<(Id, usize)> = vec![];
        fn walk(kids: &BTreeMap<Option<Id>, Vec<Id>>, parent: Option<Id>, depth: usize, out: &mut Vec<(Id, usize)>) {
            for &b in kids.get(&parent).into_iter().flatten() { out.push((b, depth.min(65))); walk(kids, Some(b), depth + 1, out); }
        }
        walk(&kids, None, 0, &mut order);
        json!({
            "character": d.character,
            "bones": order.iter().filter_map(|(id, n)| d.bone(*id).map(|b| (b, *n))).map(|(b, n)| json!({
                "id": b.id, "name": b.name, "parent": b.parent, "depth": n, "color": b.color, "locked": b.locked,
                "hidden": b.hidden, "fixed_angle": b.fixed_angle, "squash": b.squash, "group": b.group, "part": b.part, "length": b.length, "limit": b.limit,
                "children": kids.get(&Some(b.id)).map_or(0, |v| v.len()),
                "layers": bone_layers.get(&b.id).map(|v| v.iter().copied().collect::<Vec<_>>()).unwrap_or_default(),
            })).collect::<Vec<_>>(),
            "layers": d.layers.iter().map(|l| json!({"id": l.id, "name": l.name, "part": l.part, "view": l.view,
                "bones": influence.get(&l.id).map(|s| s.iter().copied().collect::<Vec<_>>()).unwrap_or_default(),
                "rigid": l.bone.is_some()})).collect::<Vec<_>>(),
        })
    }
}
