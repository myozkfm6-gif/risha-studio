//! ناقل الأوامر: كل تعديل على المشروع أمر ذري له عكس (تراجع/إعادة) ويمكن تجميع الأوامر في معاملة.
use crate::anim::upsert_key;
use crate::geom::Affine;
use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    SetDoc {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        width: Option<u32>,
        #[serde(default)]
        height: Option<u32>,
        #[serde(default)]
        fps: Option<u32>,
        #[serde(default)]
        frames: Option<u32>,
        #[serde(default)]
        background: Option<u32>,
    },
    /// يضيف طبقة رسم جديدة (id يُخصص تلقائياً إذا كان 0).
    AddLayer {
        name: String,
        #[serde(default)]
        index: Option<usize>,
    },
    InsertLayer { index: usize, layer: Layer },
    RemoveLayer { id: Id },
    MoveLayer { id: Id, to: usize },
    /// يبدّل قائمة مقاطع الصوت كلها (العكس: القائمة القديمة).
    SetAudio { clips: Vec<AudioClip> },
    /// يشغّل/يطفي تكرار حركة هدف.
    SetCycle { target: Target, on: bool },
    /// يبدّل قائمة طبقات الحركة كلها (إضافة/تعديل/حذف شريط = أمر وحد ينرجع).
    SetStrips { strips: Vec<Strip> },
    /// يبدّل مفاتيح طبقة تبديل (اختيار خيار بإطار) — ينرجع بالتراجع.
    SetSwitchKeys { id: Id, keys: Vec<[u32; 2]> },
    ReplaceLayer { layer: Layer },
    /// الأنماط الموحدة ومجموعات العظام البديلة.
    SetPlus { plus: Option<Box<crate::plus::DocPlus>> },
    SetLayer {
        id: Id,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        visible: Option<bool>,
        #[serde(default)]
        locked: Option<bool>,
        #[serde(default)]
        opacity: Option<f32>,
        #[serde(default)]
        blend: Option<Blend>,
        /// null يفك الربط، رقم يربط بعظمة.
        #[serde(default, with = "double_option")]
        bone: Option<Option<Id>>,
        /// null يشيل القناع، رقم يخلي طبقة ثانية قناعاً لهاي الطبقة.
        #[serde(default, with = "double_option")]
        clip: Option<Option<Id>>,
        #[serde(default)]
        clip_invert: Option<bool>,
    },
    /// يضيف خطوطاً إلى الخلية المعروضة عند `frame` (تنشأ خلية عند 0 إن لم توجد).
    AddStrokes { layer: Id, frame: u32, strokes: Vec<Stroke> },
    RemoveStrokes { layer: Id, ids: Vec<Id> },
    RestoreStrokes { layer: Id, items: Vec<(u32, usize, Stroke)> },
    /// يستبدل خطوطاً موجودة بنفس المعرّف (لون، نقاط، أوزان...).
    SetStrokes { layer: Id, strokes: Vec<Stroke> },
    TransformStrokes { layer: Id, ids: Vec<Id>, m: [f32; 6] },
    /// خلية رسم جديدة (فارغة أو نسخة من الخلية المعروضة) عند إطار.
    AddCell {
        layer: Id,
        frame: u32,
        #[serde(default)]
        copy: bool,
    },
    RemoveCell { layer: Id, frame: u32 },
    RestoreCell { layer: Id, cell: Cell },
    AddBone { bone: Bone },
    RemoveBone { id: Id },
    ReplaceBone { bone: Bone },
    SetKey {
        target: Target,
        channel: Channel,
        frame: f32,
        value: f32,
        #[serde(default = "default_interp")]
        interp: Interp,
    },
    RemoveKey { target: Target, channel: Channel, frame: f32 },
    ReplaceTracks { tracks: Vec<Track> },
    ReplaceIk { chains: Vec<IkChain> },
    /// يستبدل قائمة الفيزياء والمؤثرات والكاميرا (معرّف 0 يُخصص تلقائياً).
    ReplaceFx {
        fx: Vec<crate::fx::Fx>,
        #[serde(default)]
        camera: Option<crate::fx::Camera>,
    },
    /// ربط الخطوط: "auto" أوزان تلقائية، أو null لفكّ الربط.
    BindStrokes {
        layer: Id,
        ids: Vec<Id>,
        #[serde(default)]
        auto: bool,
    },
    Batch { cmds: Vec<Command> },
    Snapshot { doc: Box<Document> },
}

fn default_interp() -> Interp {
    Interp::Ease
}

mod double_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer, T: Serialize>(v: &Option<Option<T>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            None => s.serialize_none(),
            Some(inner) => inner.serialize(s),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
        Ok(Some(Option::<T>::deserialize(d)?))
    }
}

pub struct Outcome {
    pub inverse: Command,
    pub result: Value,
}

fn err<T>(m: impl Into<String>) -> Result<T, String> {
    Err(m.into())
}

/// ينفّذ أمراً على المشروع ويعيد عكسه. عند الخطأ لا يتغير شيء.
pub fn apply(doc: &mut Document, cmd: Command) -> Result<Outcome, String> {
    use Command::*;
    match cmd {
        SetDoc { name, width, height, fps, frames, background } => {
            let inverse = SetDoc {
                name: name.as_ref().map(|_| doc.name.clone()),
                width: width.map(|_| doc.width),
                height: height.map(|_| doc.height),
                fps: fps.map(|_| doc.fps),
                frames: frames.map(|_| doc.frames),
                background: background.map(|_| doc.background),
            };
            if let Some(v) = name {
                doc.name = v.chars().take(120).collect();
            }
            if let Some(v) = width {
                doc.width = v.clamp(16, 8192);
            }
            if let Some(v) = height {
                doc.height = v.clamp(16, 8192);
            }
            if let Some(v) = fps {
                doc.fps = v.clamp(1, 120);
            }
            if let Some(v) = frames {
                doc.frames = v.clamp(1, 100_000);
            }
            if let Some(v) = background {
                doc.background = v;
            }
            Ok(Outcome { inverse, result: Value::Null })
        }
        AddLayer { name, index } => {
            let id = doc.alloc();
            let idx = index.unwrap_or(doc.layers.len()).min(doc.layers.len());
            doc.layers.insert(idx, Layer::new_draw(id, &name));
            Ok(Outcome { inverse: RemoveLayer { id }, result: json!({ "id": id }) })
        }
        InsertLayer { index, mut layer } => {
            if layer.id == 0 {
                layer.id = doc.alloc();
            }
            if doc.layer(layer.id).is_some() {
                return err("طبقة بنفس المعرّف موجودة");
            }
            if let Some(b) = layer.bone {
                if doc.bone(b).is_none() {
                    return err("العظمة غير موجودة");
                }
            }
            doc.next_id = doc.next_id.max(layer.id + 1);
            let id = layer.id;
            let idx = index.min(doc.layers.len());
            doc.layers.insert(idx, layer);
            Ok(Outcome { inverse: RemoveLayer { id }, result: json!({ "id": id }) })
        }
        RemoveLayer { id } => {
            let idx = doc.layer_index(id).ok_or("الطبقة غير موجودة")?;
            let old_tracks = doc.tracks.clone();
            let layer = doc.layers.remove(idx);
            doc.tracks.retain(|t| t.target != Target::Layer(id));
            let mut inv = vec![InsertLayer { index: idx, layer }];
            // الطبقات المقنوعة بهاي الطبقة ترجع بلا قناع (والتراجع يرجّعه)
            for l in doc.layers.iter_mut().filter(|l| l.clip == Some(id)) {
                l.clip = None;
                inv.push(SetLayer { id: l.id, name: None, visible: None, locked: None, opacity: None, blend: None, bone: None, clip: Some(Some(id)), clip_invert: None });
            }
            if old_tracks.len() != doc.tracks.len() {
                inv.push(ReplaceTracks { tracks: old_tracks });
            }
            let old_fx = doc.fx.clone();
            doc.fx.retain(|f| match f {
                crate::fx::Fx::Parallax { layer, .. } => *layer != id,
                crate::fx::Fx::Particles(p) => p.layer != Some(id),
                _ => true,
            });
            if old_fx.len() != doc.fx.len() {
                inv.push(ReplaceFx { fx: old_fx, camera: doc.camera.clone() });
            }
            Ok(Outcome { inverse: Batch { cmds: inv }, result: Value::Null })
        }
        SetAudio { mut clips } => {
            for c in clips.iter_mut() {
                if !doc.assets.iter().any(|a| a.id == c.asset) { return err("ملف الصوت غير موجود بالمشروع"); }
                if c.id == 0 { c.id = doc.alloc(); }
                c.volume = c.volume.clamp(0.0, 2.0);
                c.start = c.start.max(0.0);
                c.trim = c.trim.max(0.0);
            }
            let old = std::mem::replace(&mut doc.audio, clips);
            Ok(Outcome { inverse: SetAudio { clips: old }, result: json!(doc.audio) })
        }
        SetSwitchKeys { id, mut keys } => {
            let sw = doc.switches.iter_mut().find(|s| s.id == id).ok_or("طبقة التبديل مو موجودة")?;
            keys.sort_by_key(|k| k[0]);
            keys.dedup_by_key(|k| k[0]);
            let old = std::mem::replace(&mut sw.keys, keys);
            Ok(Outcome { inverse: SetSwitchKeys { id, keys: old }, result: Value::Null })
        }
        SetPlus { plus } => {
            let old = std::mem::replace(&mut doc.plus, plus.filter(|p| **p != Default::default()));
            Ok(Outcome { inverse: SetPlus { plus: old }, result: Value::Null })
        }
        SetStrips { strips } => {
            let old = std::mem::replace(&mut doc.strips, strips);
            Ok(Outcome { inverse: SetStrips { strips: old }, result: Value::Null })
        }
        SetCycle { target, on } => {
            let was = doc.cycles.contains(&target);
            doc.cycles.retain(|t| *t != target);
            if on { doc.cycles.push(target); }
            Ok(Outcome { inverse: SetCycle { target, on: was }, result: Value::Null })
        }
        MoveLayer { id, to } => {
            let from = doc.layer_index(id).ok_or("الطبقة غير موجودة")?;
            let l = doc.layers.remove(from);
            let to = to.min(doc.layers.len());
            doc.layers.insert(to, l);
            Ok(Outcome { inverse: MoveLayer { id, to: from }, result: Value::Null })
        }
        ReplaceLayer { layer } => {
            let idx = doc.layer_index(layer.id).ok_or("الطبقة غير موجودة")?;
            let old = std::mem::replace(&mut doc.layers[idx], layer);
            Ok(Outcome { inverse: ReplaceLayer { layer: old }, result: Value::Null })
        }
        SetLayer { id, name, visible, locked, opacity, blend, bone, clip, clip_invert } => {
            if let Some(Some(b)) = bone {
                if doc.bone(b).is_none() {
                    return err("العظمة غير موجودة");
                }
            }
            if let Some(Some(c)) = clip {
                if c == id || doc.layer(c).is_none() {
                    return err("طبقة القناع غير موجودة");
                }
            }
            let l = doc.layer_mut(id).ok_or("الطبقة غير موجودة")?;
            let inverse = SetLayer {
                id,
                name: name.as_ref().map(|_| l.name.clone()),
                visible: visible.map(|_| l.visible),
                locked: locked.map(|_| l.locked),
                opacity: opacity.map(|_| l.opacity),
                blend: blend.map(|_| l.blend),
                bone: bone.map(|_| l.bone),
                clip: clip.map(|_| l.clip),
                clip_invert: clip_invert.map(|_| l.clip_invert),
            };
            if let Some(v) = name {
                l.name = v.chars().take(80).collect();
            }
            if let Some(v) = visible {
                l.visible = v;
            }
            if let Some(v) = locked {
                l.locked = v;
            }
            if let Some(v) = opacity {
                l.opacity = v.clamp(0.0, 1.0);
            }
            if let Some(v) = blend {
                l.blend = v;
            }
            if let Some(v) = bone {
                l.bone = v;
            }
            if let Some(v) = clip {
                l.clip = v;
            }
            if let Some(v) = clip_invert {
                l.clip_invert = v;
            }
            Ok(Outcome { inverse, result: Value::Null })
        }
        AddStrokes { layer, frame, mut strokes } => {
            if doc.layer(layer).map_or(false, |l| l.symbol_of.is_some()) {
                return err("هذي نسخة رمز: ارسم على الطبقة الأصل وتتغير كل النسخ (أو فكّ النسخة)");
            }
            if strokes.iter().any(|s| s.points.is_empty() || s.points.iter().any(|p| !p.x.is_finite() || !p.y.is_finite())) {
                return err("خط بنقاط غير صالحة");
            }
            let mut ids = vec![];
            for s in strokes.iter_mut() {
                if s.id == 0 {
                    s.id = doc.alloc();
                }
                ids.push(s.id);
            }
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            if l.locked {
                return err("الطبقة مقفلة");
            }
            if l.kind != LayerKind::Draw {
                return err("لا يمكن الرسم على طبقة صورة");
            }
            let ci = match Document::cell_index_at(l, frame) {
                Some(i) => i,
                None => {
                    l.cells.push(Cell { frame: 0, strokes: vec![] });
                    l.cells.sort_by_key(|c| c.frame);
                    Document::cell_index_at(l, frame).unwrap()
                }
            };
            l.cells[ci].strokes.extend(strokes);
            Ok(Outcome { inverse: RemoveStrokes { layer, ids: ids.clone() }, result: json!({ "ids": ids }) })
        }
        RemoveStrokes { layer, ids } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            let mut items = vec![];
            for c in l.cells.iter_mut() {
                let mut i = 0;
                while i < c.strokes.len() {
                    if ids.contains(&c.strokes[i].id) {
                        items.push((c.frame, i + items.iter().filter(|(f, _, _)| *f == c.frame).count(), c.strokes.remove(i)));
                    } else {
                        i += 1;
                    }
                }
            }
            Ok(Outcome { inverse: RestoreStrokes { layer, items }, result: Value::Null })
        }
        RestoreStrokes { layer, items } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            let mut ids = vec![];
            for (frame, index, s) in items {
                ids.push(s.id);
                let c = match l.cells.iter_mut().position(|c| c.frame == frame) {
                    Some(ci) => &mut l.cells[ci],
                    None => {
                        l.cells.push(Cell { frame, strokes: vec![] });
                        l.cells.sort_by_key(|c| c.frame);
                        let ci = l.cells.iter().position(|c| c.frame == frame).unwrap();
                        &mut l.cells[ci]
                    }
                };
                let at = index.min(c.strokes.len());
                c.strokes.insert(at, s);
            }
            Ok(Outcome { inverse: RemoveStrokes { layer, ids }, result: Value::Null })
        }
        SetStrokes { layer, strokes } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            let mut old = vec![];
            for ns in strokes {
                let mut found = false;
                for c in l.cells.iter_mut() {
                    if let Some(s) = c.strokes.iter_mut().find(|s| s.id == ns.id) {
                        old.push(std::mem::replace(s, ns.clone()));
                        found = true;
                        break;
                    }
                }
                if !found {
                    // نعيد ما تغيّر قبل الخطأ
                    for o in old.drain(..) {
                        for c in l.cells.iter_mut() {
                            if let Some(s) = c.strokes.iter_mut().find(|s| s.id == o.id) {
                                *s = o.clone();
                            }
                        }
                    }
                    return err(format!("الخط {} غير موجود", ns.id));
                }
            }
            Ok(Outcome { inverse: SetStrokes { layer, strokes: old }, result: Value::Null })
        }
        TransformStrokes { layer, ids, m } => {
            let a = Affine::from_array(m);
            if !a.is_finite() {
                return err("تحويل غير صالح");
            }
            let inv = a.invert().ok_or("تحويل لا يُعكس")?;
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            if l.locked {
                return err("الطبقة مقفلة");
            }
            let mut old = vec![];
            for c in l.cells.iter_mut() {
                for s in c.strokes.iter_mut().filter(|s| ids.contains(&s.id)) {
                    old.push(s.clone());
                    let scale = a.det().abs().sqrt();
                    for p in s.points.iter_mut() {
                        let (x, y) = a.apply(p.x, p.y);
                        p.x = x;
                        p.y = y;
                    }
                    if let Some(j) = s.joints.as_mut() { j.map(|x, y| a.apply(x, y)); }
                    if (scale - 1.0).abs() > 1e-4 {
                        s.width = (s.width * scale).clamp(0.2, 2000.0);
                    }
                }
            }
            let _ = inv;
            Ok(Outcome { inverse: SetStrokes { layer, strokes: old }, result: Value::Null })
        }
        AddCell { layer, frame, copy } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            if l.kind != LayerKind::Draw {
                return err("طبقات الصور ليس لها خلايا رسم");
            }
            if l.cells.iter().any(|c| c.frame == frame) {
                return err("توجد خلية بهذا الإطار");
            }
            let strokes = if copy {
                Document::cell_index_at(l, frame).map(|i| l.cells[i].strokes.clone()).unwrap_or_default()
            } else {
                vec![]
            };
            let mut strokes = strokes;
            for s in strokes.iter_mut() {
                s.id = 0;
            }
            // معرّفات جديدة للنسخ
            let need = strokes.len() as u64;
            let start = doc.next_id;
            doc.next_id += need;
            let l = doc.layer_mut(layer).unwrap();
            for (k, s) in strokes.iter_mut().enumerate() {
                s.id = start + k as u64;
            }
            l.cells.push(Cell { frame, strokes });
            l.cells.sort_by_key(|c| c.frame);
            Ok(Outcome { inverse: RemoveCell { layer, frame }, result: Value::Null })
        }
        RemoveCell { layer, frame } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            let i = l.cells.iter().position(|c| c.frame == frame).ok_or("لا توجد خلية بهذا الإطار")?;
            let cell = l.cells.remove(i);
            Ok(Outcome { inverse: RestoreCell { layer, cell }, result: Value::Null })
        }
        RestoreCell { layer, cell } => {
            let l = doc.layer_mut(layer).ok_or("الطبقة غير موجودة")?;
            if l.cells.iter().any(|c| c.frame == cell.frame) {
                return err("توجد خلية بهذا الإطار");
            }
            let frame = cell.frame;
            l.cells.push(cell);
            l.cells.sort_by_key(|c| c.frame);
            Ok(Outcome { inverse: RemoveCell { layer, frame }, result: Value::Null })
        }
        AddBone { mut bone } => {
            if bone.id == 0 {
                bone.id = doc.alloc();
            } else if doc.bone(bone.id).is_some() || doc.layer(bone.id).is_some() {
                return err("معرّف مستخدم");
            }
            if let Some(p) = bone.parent {
                if doc.bone(p).is_none() {
                    return err("العظمة الأب غير موجودة");
                }
            }
            if ![bone.x, bone.y, bone.rot, bone.sx, bone.sy, bone.length].iter().all(|v| v.is_finite()) {
                return err("قيم عظمة غير صالحة");
            }
            doc.next_id = doc.next_id.max(bone.id + 1);
            let id = bone.id;
            doc.bones.push(bone);
            Ok(Outcome { inverse: RemoveBone { id }, result: json!({ "id": id }) })
        }
        RemoveBone { id } => {
            if doc.bone(id).is_none() {
                return err("العظمة غير موجودة");
            }
            let snapshot = Box::new(doc.clone());
            // الأبناء ينتقلون لأب العظمة المحذوفة مع الحفاظ على موضعهم العالمي
            let rest = crate::rig::world(doc, &crate::rig::rest_locals(doc));
            let bi = doc.bone_index(id).unwrap();
            let gp = doc.bones[bi].parent;
            let gp_world = gp.and_then(|g| doc.bone_index(g)).map(|g| rest[g]).unwrap_or_default();
            let gp_inv = gp_world.invert().unwrap_or_default();
            for i in 0..doc.bones.len() {
                if doc.bones[i].parent == Some(id) {
                    let l = gp_inv.mul(&rest[i]);
                    let b = &mut doc.bones[i];
                    b.parent = gp;
                    b.x = l.tx;
                    b.y = l.ty;
                    b.rot = l.angle();
                }
            }
            doc.bones.remove(bi);
            doc.tracks.retain(|t| t.target != Target::Bone(id));
            for c in doc.ik_chains.iter_mut() {
                c.bones.retain(|b| *b != id);
            }
            doc.ik_chains.retain(|c| c.bones.len() >= 2);
            // المؤثرات المربوطة بالعظمة المحذوفة أو بسلسلة انحذفت تنشال (التراجع يرجعها من النسخة).
            let chains: Vec<Id> = doc.ik_chains.iter().map(|c| c.id).collect();
            // قطعة من الشخصية انحذفت: الاستدارة تبقى للباقي
            for f in doc.fx.iter_mut() { if let crate::fx::Fx::Facing { pivot, tops, head, .. } = f { if *pivot != id { tops.retain(|t| *t != id); if head.is_some_and(|h| h.bone == id) { *head = None; } } } }
            doc.fx.retain(|f| !f.bones().contains(&id) && !matches!(f, crate::fx::Fx::IkPin { chain, .. } if !chains.contains(chain)));
            for l in doc.layers.iter_mut() {
                if l.bone == Some(id) {
                    l.bone = gp;
                }
                for c in l.cells.iter_mut() {
                    for s in c.strokes.iter_mut() {
                        if let Some(sk) = s.skin.as_mut() {
                            for w in sk.iter_mut() {
                                if w.b0 == id {
                                    match gp {
                                        Some(g) => w.b0 = g,
                                        None => {
                                            w.b0 = w.b1;
                                            w.w0 += w.w1;
                                            w.w1 = 0.0;
                                        }
                                    }
                                }
                                if w.b1 == id {
                                    w.b1 = gp.unwrap_or(w.b0);
                                }
                            }
                            if sk.iter().any(|w| w.b0 == id || w.b1 == id) {
                                s.skin = None;
                            }
                        }
                    }
                }
            }
            Ok(Outcome { inverse: Snapshot { doc: snapshot }, result: Value::Null })
        }
        ReplaceBone { bone } => {
            if !crate::rig::can_parent(doc, bone.id, bone.parent) {
                return err("هذا الربط يصنع حلقة بالهيكل");
            }
            if let Some(p) = bone.parent {
                if doc.bone(p).is_none() {
                    return err("العظمة الأب غير موجودة");
                }
            }
            let b = doc.bone_mut(bone.id).ok_or("العظمة غير موجودة")?;
            let old = std::mem::replace(b, bone);
            Ok(Outcome { inverse: ReplaceBone { bone: old }, result: Value::Null })
        }
        SetKey { target, channel, frame, value, interp } => {
            if !value.is_finite() || !frame.is_finite() || frame < 0.0 {
                return err("قيمة مفتاح غير صالحة");
            }
            match target {
                Target::Bone(b) if doc.bone(b).is_none() => return err("العظمة غير موجودة"),
                Target::Layer(l) if doc.layer(l).is_none() => return err("الطبقة غير موجودة"),
                Target::Controller(c) if doc.controller(c).is_none() => return err("وحدة التحكم غير موجودة"),
                _ => {}
            }
            let ti = match doc.tracks.iter().position(|t| t.target == target && t.channel == channel) {
                Some(i) => i,
                None => {
                    doc.tracks.push(Track { target, channel, keys: vec![] });
                    doc.tracks.len() - 1
                }
            };
            let old = upsert_key(&mut doc.tracks[ti].keys, Key { frame, value, interp });
            let inverse = match old {
                Some(k) => SetKey { target, channel, frame: k.frame, value: k.value, interp: k.interp },
                None => RemoveKey { target, channel, frame },
            };
            Ok(Outcome { inverse, result: Value::Null })
        }
        RemoveKey { target, channel, frame } => {
            let ti = doc.tracks.iter().position(|t| t.target == target && t.channel == channel).ok_or("لا يوجد مسار")?;
            let ki = doc.tracks[ti].keys.iter().position(|k| (k.frame - frame).abs() < 1e-4).ok_or("لا يوجد مفتاح")?;
            let k = doc.tracks[ti].keys.remove(ki);
            if doc.tracks[ti].keys.is_empty() {
                doc.tracks.remove(ti);
            }
            Ok(Outcome { inverse: SetKey { target, channel, frame: k.frame, value: k.value, interp: k.interp }, result: Value::Null })
        }
        ReplaceTracks { tracks } => {
            let old = std::mem::replace(&mut doc.tracks, tracks);
            Ok(Outcome { inverse: ReplaceTracks { tracks: old }, result: Value::Null })
        }
        ReplaceIk { chains } => {
            for c in &chains {
                if c.bones.len() < 2 || c.bones.iter().any(|b| doc.bone(*b).is_none()) {
                    return err("سلسلة IK غير صالحة");
                }
            }
            let old = std::mem::replace(&mut doc.ik_chains, chains);
            Ok(Outcome { inverse: ReplaceIk { chains: old }, result: Value::Null })
        }
        ReplaceFx { mut fx, camera } => {
            for f in fx.iter_mut() {
                f.validate(doc)?;
                if f.id() == 0 {
                    let id = doc.alloc();
                    f.set_id(id);
                }
            }
            if let Some(c) = &camera {
                if !(c.x.is_finite() && c.y.is_finite() && c.zoom.is_finite() && c.zoom > 0.0 && c.rot.is_finite()) {
                    return err("كاميرا غير صالحة");
                }
            }
            let old = std::mem::replace(&mut doc.fx, fx);
            let old_cam = std::mem::replace(&mut doc.camera, camera);
            Ok(Outcome { inverse: ReplaceFx { fx: old, camera: old_cam }, result: Value::Null })
        }
        BindStrokes { layer, ids, auto } => {
            let rest = crate::rig::world(doc, &crate::rig::rest_locals(doc));
            let mut weights: Vec<(Id, Option<Vec<SkinW>>)> = vec![];
            {
                let l = doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                for c in &l.cells {
                    for s in c.strokes.iter().filter(|s| ids.contains(&s.id)) {
                        let w = if auto { crate::rig::auto_weights(doc, &rest, &s.points) } else { None };
                        if auto && w.is_none() {
                            return err("لا توجد عظام للربط");
                        }
                        weights.push((s.id, w));
                    }
                }
            }
            let l = doc.layer_mut(layer).unwrap();
            let mut old = vec![];
            for c in l.cells.iter_mut() {
                for s in c.strokes.iter_mut() {
                    if let Some((_, w)) = weights.iter().find(|(id, _)| *id == s.id) {
                        old.push(s.clone());
                        s.skin = w.clone();
                    }
                }
            }
            let n = old.len();
            Ok(Outcome { inverse: SetStrokes { layer, strokes: old }, result: json!({ "bound": n }) })
        }
        Batch { cmds } => {
            let mut inverses = vec![];
            let mut results = vec![];
            for c in cmds {
                match apply(doc, c) {
                    Ok(o) => {
                        inverses.push(o.inverse);
                        results.push(o.result);
                    }
                    Err(e) => {
                        // تراجع عن ما نُفّذ من الدفعة
                        for inv in inverses.into_iter().rev() {
                            let _ = apply(doc, inv);
                        }
                        return Err(e);
                    }
                }
            }
            inverses.reverse();
            Ok(Outcome { inverse: Batch { cmds: inverses }, result: Value::Array(results) })
        }
        Snapshot { doc: d } => {
            d.validate()?;
            let old = std::mem::replace(doc, *d);
            Ok(Outcome { inverse: Snapshot { doc: Box::new(old) }, result: Value::Null })
        }
    }
}

/// المحرك: المشروع + سجل التراجع + المعاملات.
pub struct History {
    pub undo: Vec<Command>,
    pub redo: Vec<Command>,
    /// أوامر معاملة مفتوحة (مثلاً سحب عظمة): تُدمج في خطوة تراجع واحدة.
    pub txn: Option<Vec<Command>>,
    pub limit: usize,
}

impl Default for History {
    fn default() -> Self {
        History { undo: vec![], redo: vec![], txn: None, limit: 300 }
    }
}

impl History {
    pub fn exec(&mut self, doc: &mut Document, cmd: Command) -> Result<Value, String> {
        let o = apply(doc, cmd)?;
        match self.txn.as_mut() {
            Some(t) => t.push(o.inverse),
            None => self.push(o.inverse),
        }
        self.redo.clear();
        Ok(o.result)
    }

    fn push(&mut self, inv: Command) {
        self.undo.push(inv);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
    }

    pub fn begin(&mut self) {
        if self.txn.is_none() {
            self.txn = Some(vec![]);
        }
    }

    pub fn commit(&mut self) {
        if let Some(mut t) = self.txn.take() {
            if !t.is_empty() {
                t.reverse();
                self.push(Command::Batch { cmds: t });
            }
        }
    }

    /// يلغي المعاملة ويرجع المشروع لما قبلها.
    pub fn rollback(&mut self, doc: &mut Document) {
        if let Some(t) = self.txn.take() {
            for inv in t.into_iter().rev() {
                let _ = apply(doc, inv);
            }
        }
    }

    pub fn undo(&mut self, doc: &mut Document) -> Result<bool, String> {
        self.commit();
        let Some(c) = self.undo.pop() else { return Ok(false) };
        let o = apply(doc, c)?;
        self.redo.push(o.inverse);
        Ok(true)
    }

    pub fn redo(&mut self, doc: &mut Document) -> Result<bool, String> {
        let Some(c) = self.redo.pop() else { return Ok(false) };
        let o = apply(doc, c)?;
        self.push(o.inverse);
        Ok(true)
    }
}
