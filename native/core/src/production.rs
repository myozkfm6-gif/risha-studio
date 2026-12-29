//! قسم «تحريك وإنتاج»: الشخصيات بالمشهد (كل هيكل عظام = شخصية)، نقلها وتكبيرها وترتيبها،
//! عصا لعظمة وحدة، تسجيل حركة العصا بأمر واحد، ومكان وحجم الصور المستوردة.
use crate::model::*;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const NAME: &str = "rig_name.";

fn num(a: &Value, k: &str) -> Option<f32> { a.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).filter(|v| v.is_finite()) }
fn id_of(a: &Value, k: &str) -> Result<Id, String> { a.get(k).and_then(|v| v.as_u64()).ok_or_else(|| format!("حقل ناقص: {k}")) }

/// هيكل واحد: أول عظمة جذر وكل العظام المتصلة بيه (سلاسل IK والعظام الذكية تعتبر متصلة).
pub struct Rig { pub root: Id, pub name: String, pub bones: BTreeSet<Id>, pub layers: Vec<Id> }

pub fn rigs(doc: &Document) -> Vec<Rig> {
    let infl: Vec<(Id, BTreeSet<Id>)> = doc.layers.iter().map(|l| (l.id, crate::intel::layer_influence(l).0.into_iter().collect())).collect();
    let mut out: Vec<Rig> = crate::cast::groups(doc).into_iter().enumerate().filter_map(|(n, bones)| {
        let root = doc.bones.iter().find(|b| bones.contains(&b.id) && b.parent.map_or(true, |p| !bones.contains(&p)))?;
        let name = doc.meta.get(&format!("{NAME}{}", root.id)).cloned()
            .or_else(|| crate::cast::rig_name(doc, root.id))
            .or_else(|| doc.bones.iter().filter(|b| bones.contains(&b.id)).find_map(|b| b.owner.clone()))
            // اسم عام للجذر ما يفيد بالقائمة
            .or_else(|| (!["الجذر", "root", "Root"].contains(&root.name.trim())).then(|| root.name.clone()))
            .unwrap_or_else(|| format!("شخصية {}", n + 1));
        let layers = infl.iter().filter(|(_, b)| b.iter().any(|b| bones.contains(b))).map(|(l, _)| *l).collect();
        Some(Rig { root: root.id, name, bones, layers })
    }).collect();
    out.sort_by_key(|r| std::cmp::Reverse(r.bones.len()));
    out
}

fn rig_of(doc: &Document, a: &Value) -> Result<Rig, String> {
    let root = id_of(a, "root")?;
    rigs(doc).into_iter().find(|r| r.bones.contains(&root)).ok_or_else(|| "الشخصية غير موجودة".into())
}

fn set_key(doc: &mut Document, target: Target, channel: Channel, frame: f32, value: f32) {
    let i = doc.tracks.iter().position(|t| t.target == target && t.channel == channel)
        .unwrap_or_else(|| { doc.tracks.push(Track { target, channel, keys: vec![] }); doc.tracks.len() - 1 });
    let keys = &mut doc.tracks[i].keys;
    match keys.iter_mut().find(|k| (k.frame - frame).abs() < 0.5) {
        Some(k) => k.value = value,
        None => {
            let at = keys.iter().position(|k| k.frame > frame).unwrap_or(keys.len());
            keys.insert(at, Key { frame, value, interp: Interp::Linear });
        }
    }
}

/// نقل وتكبير شخصية كاملة. `frame` موجود = مفتاح بهالإطار (حركة)، وإلا تتغير الوقفة وكل المفاتيح وياها.
fn transform(doc: &mut Document, rig: &Rig, dx: f32, dy: f32, scale: f32, frame: Option<f32>) {
    let pose = frame.map(|f| crate::anim::evaluate_keys(doc, f));
    let main = doc.bones.iter().position(|b| b.id == rig.root).unwrap_or(0);
    let (cx, cy) = (doc.bones[main].x, doc.bones[main].y);
    let tops: Vec<usize> = doc.bones.iter().enumerate()
        .filter(|(_, b)| rig.bones.contains(&b.id) && b.parent.map_or(true, |p| !rig.bones.contains(&p))).map(|(i, _)| i).collect();
    for i in tops {
        let b = doc.bones[i].clone();
        let target = Target::Bone(b.id);
        let k = scale.clamp(0.05, 20.0);
        match (frame, &pose) {
            (Some(f), Some(p)) => {
                let now = &p.locals[i];
                let m = &p.locals[main];
                let x = m.x + (now.x - m.x) * k + dx;
                let y = m.y + (now.y - m.y) * k + dy;
                set_key(doc, target, Channel::X, f, x);
                set_key(doc, target, Channel::Y, f, y);
                if (k - 1.0).abs() > 1e-4 { set_key(doc, target, Channel::Sx, f, now.sx * k); set_key(doc, target, Channel::Sy, f, now.sy * k); }
            }
            _ => {
                let (x, y) = (cx + (b.x - cx) * k + dx, cy + (b.y - cy) * k + dy);
                for t in doc.tracks.iter_mut().filter(|t| t.target == target) {
                    for key in &mut t.keys {
                        match t.channel {
                            Channel::X => key.value = cx + (key.value - cx) * k + dx,
                            Channel::Y => key.value = cy + (key.value - cy) * k + dy,
                            Channel::Sx | Channel::Sy => key.value *= k,
                            _ => {}
                        }
                    }
                }
                let bm = &mut doc.bones[i];
                bm.x = x; bm.y = y; bm.sx *= k; bm.sy *= k;
            }
        }
    }
}

/// عصا لعظمة: دائرة تدور العظمة، أو (move) عصا تنقلها. `ui` = [س، ص] كنسبة من الشاشة.
fn add_stick(doc: &mut Document, bone: Id, moving: bool, ui: [f32; 2]) -> Result<Id, String> {
    let b = doc.bone(bone).ok_or("العظمة غير موجودة")?.clone();
    let kind = if moving { "stick_move" } else { "stick" };
    if let Some(c) = doc.controllers.iter().find(|c| c.kind == kind && c.bindings.iter().any(|x| x.target == Target::Bone(bone))) { return Ok(c.id); }
    let bind = |channel, axis, scale| CtlBinding { target: Target::Bone(bone), channel, axis, scale, offset: 0.0 };
    let bindings = if moving {
        let reach = doc.height as f32 * 0.25;
        vec![bind(Channel::X, Axis::X, reach), bind(Channel::Y, Axis::Y, reach)]
    } else { vec![bind(Channel::Rot, Axis::Angle, 1.0)] };
    let id = doc.alloc();
    doc.controllers.push(Controller { id, name: b.name, kind: kind.into(), value: [0.0, 0.0],
        ui: [ui[0].clamp(0.0, 1.0), ui[1].clamp(0.0, 1.0), 28.0], visible: true, locked: false, bindings, actions: vec![] });
    Ok(id)
}

impl crate::Engine {
    pub(crate) fn production_call(&mut self, method: &str, a: &Value) -> Option<Result<Value, String>> {
        Some(match method {
            "rigs" => {
                let d = &self.doc;
                Ok(json!(rigs(d).iter().map(|r| {
                    let root = d.bone(r.root);
                    let hidden = d.bones.iter().filter(|b| r.bones.contains(&b.id)).all(|b| b.hidden)
                        && !r.layers.is_empty() && d.layers.iter().filter(|l| r.layers.contains(&l.id)).all(|l| !l.visible);
                    json!({"root": r.root, "name": r.name, "bones": r.bones, "layers": r.layers, "hidden": hidden,
                        "locked": root.map_or(false, |b| b.locked)})
                }).collect::<Vec<_>>()))
            }
            "keyed_frames" => {
                // الإطارات الي بيها مفاتيح لهالعظام أو لعصيها (فارغة = كل العظام)
                let ids: BTreeSet<Id> = a.get("bones").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
                let d = &self.doc;
                let mine = |b: Id| ids.is_empty() || ids.contains(&b);
                let out: BTreeSet<u32> = d.tracks.iter().filter(|t| match t.target {
                    Target::Bone(b) => mine(b),
                    Target::Controller(c) => d.controllers.iter().find(|x| x.id == c).map_or(false, |x| x.bindings.iter().any(|x| matches!(x.target, Target::Bone(b) if mine(b)))),
                    _ => false,
                }).flat_map(|t| t.keys.iter().map(|k| k.frame.max(0.0).round() as u32)).collect();
                Ok(json!(out))
            }
            "rig_rename" => (|| {
                let r = rig_of(&self.doc, a)?;
                let name = a.get("name").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).ok_or("اكتب اسم")?.to_string();
                self.edit(|d| { d.meta.insert(format!("{NAME}{}", r.root), name); Ok(Value::Null) })
            })(),
            "rig_set" => (|| {
                let r = rig_of(&self.doc, a)?;
                let visible = a.get("visible").and_then(|v| v.as_bool());
                let locked = a.get("locked").and_then(|v| v.as_bool());
                self.edit(|d| {
                    for b in d.bones.iter_mut().filter(|b| r.bones.contains(&b.id)) {
                        if let Some(v) = visible { b.hidden = !v; }
                        if let Some(v) = locked { b.locked = v; }
                    }
                    for l in d.layers.iter_mut().filter(|l| r.layers.contains(&l.id)) {
                        if let Some(v) = visible { l.visible = v; }
                        if let Some(v) = locked { l.locked = v; }
                    }
                    Ok(Value::Null)
                })
            })(),
            "rig_transform" => (|| {
                let r = rig_of(&self.doc, a)?;
                let (dx, dy, k) = (num(a, "dx").unwrap_or(0.0), num(a, "dy").unwrap_or(0.0), num(a, "scale").unwrap_or(1.0));
                let frame = num(a, "frame").map(|f| f.max(0.0).round());
                self.edit(|d| { transform(d, &r, dx, dy, k, frame); Ok(Value::Null) })
            })(),
            "rig_order" => (|| {
                let r = rig_of(&self.doc, a)?;
                let front = a.get("front").and_then(|v| v.as_bool()).unwrap_or(true);
                if r.layers.is_empty() { return Err("الشخصية ما بيها رسم".into()); }
                self.edit(|d| {
                    let (mine, rest): (Vec<Layer>, Vec<Layer>) = std::mem::take(&mut d.layers).into_iter().partition(|l| r.layers.contains(&l.id));
                    d.layers = if front { rest.into_iter().chain(mine).collect() } else { mine.into_iter().chain(rest).collect() };
                    Ok(Value::Null)
                })
            })(),
            "stick_add" => (|| {
                let bone = id_of(a, "bone")?;
                let moving = a.get("move").and_then(|v| v.as_bool()).unwrap_or(false);
                let ui = [num(a, "x").unwrap_or(0.5), num(a, "y").unwrap_or(0.5)];
                self.edit(|d| add_stick(d, bone, moving, ui)).map(|id| json!(id))
            })(),
            "stick_all" => (|| {
                // عصا لكل عظمة ظاهرة بالشخصية، مرتبة بأعمدة من اليمين
                let r = rig_of(&self.doc, a)?;
                let rows = num(a, "rows").map_or(6, |v| (v as usize).clamp(1, 20));
                self.edit(|d| {
                    let have = d.controllers.iter().filter(|c| c.kind.starts_with("stick")).count();
                    let list: Vec<Id> = d.bones.iter().filter(|b| r.bones.contains(&b.id) && !b.hidden).map(|b| b.id).collect();
                    let mut n = 0;
                    for bone in list {
                        if d.controllers.iter().any(|c| c.kind == "stick" && c.bindings.iter().any(|x| x.target == Target::Bone(bone))) { continue; }
                        let at = have + n;
                        let cols = 10;
                        let ui = [0.95 - ((at / rows) % cols) as f32 * 0.09, 0.08 + (at % rows) as f32 * 0.84 / (rows.max(2) - 1) as f32];
                        add_stick(d, bone, false, ui)?;
                        n += 1;
                    }
                    Ok(n)
                }).map(|n| json!({"added": n}))
            })(),
            "stick_clear" => (|| {
                self.edit(|d| {
                    let ids: Vec<Id> = d.controllers.iter().filter(|c| c.kind.starts_with("stick")).map(|c| c.id).collect();
                    d.controllers.retain(|c| !ids.contains(&c.id));
                    d.tracks.retain(|t| !matches!(t.target, Target::Controller(i) if ids.contains(&i)));
                    Ok(ids.len())
                }).map(|n| json!({"removed": n}))
            })(),
            "record_stick" => (|| {
                // تسجيل الحركة الحية: كل العينات [إطار، س، ص] بأمر تراجع واحد
                let id = id_of(a, "id")?;
                let samples: Vec<[f32; 3]> = serde_json::from_value(a.get("samples").cloned().ok_or("ماكو حركة")?).map_err(|e| format!("حركة غير صالحة: {e}"))?;
                if samples.is_empty() { return Err("ماكو حركة".into()); }
                // المعاينة أثناء السحب عطّلت المسارات: نرجعها قبل التسجيل
                if let Some((oid, val, tracks)) = self.drag_origin.take() {
                    if let Some(c) = self.doc.controllers.iter_mut().find(|c| c.id == oid) { c.value = val; }
                    self.doc.tracks.extend(tracks);
                }
                self.edit(|d| {
                    let c = d.controllers.iter().find(|c| c.id == id).ok_or("العصا غير موجودة")?.clone();
                    let (lo, hi) = samples.iter().fold((f32::MAX, 0.0f32), |(l, h), s| (l.min(s[0].max(0.0).round()), h.max(s[0].max(0.0).round())));
                    for t in d.tracks.iter_mut().filter(|t| t.target == Target::Controller(id)) { t.keys.retain(|k| k.frame < lo - 0.5 || k.frame > hi + 0.5); }
                    for s in &samples {
                        let v = crate::control::dial_knob(&c, crate::control::clamp_knob(s[1], s[2]));
                        let f = s[0].max(0.0).round();
                        set_key(d, Target::Controller(id), Channel::X, f, v[0]);
                        set_key(d, Target::Controller(id), Channel::Y, f, v[1]);
                    }
                    d.frames = d.frames.max(hi as u32 + 1);
                    Ok(samples.len())
                }).map(|n| json!({"keys": n}))
            })(),
            "image_info" => Ok(json!(self.doc.layers.iter().filter_map(|l| l.image.as_ref().map(|i| json!({
                "id": l.id, "name": l.name, "visible": l.visible, "x": i.x, "y": i.y, "scale": i.sy.abs(), "regions": i.regions.len()}))).collect::<Vec<_>>())),
            "image_place" => (|| {
                let id = id_of(a, "layer")?;
                let (x, y, k, front) = (num(a, "x"), num(a, "y"), num(a, "scale"), a.get("front").and_then(|v| v.as_bool()));
                self.edit(|d| {
                    let l = d.layers.iter_mut().find(|l| l.id == id).ok_or("الصورة غير موجودة")?;
                    let im = l.image.as_mut().ok_or("الطبقة مو صورة")?;
                    if let Some(x) = x { im.x = x; }
                    if let Some(y) = y { im.y = y; }
                    if let Some(k) = k { let k = k.clamp(0.02, 20.0); im.sx = k.copysign(im.sx); im.sy = k.copysign(im.sy); }
                    if let Some(front) = front {
                        let i = d.layers.iter().position(|l| l.id == id).unwrap_or(0);
                        let l = d.layers.remove(i);
                        if front { d.layers.push(l) } else { d.layers.insert(0, l) }
                    }
                    Ok(Value::Null)
                })
            })(),
            "video_frames" => (|| {
                // فيديو مستورد: أطلس إطارات بطبقة صورة، ونبدّل المربع حسب الإطار
                let id = id_of(a, "layer")?;
                let regions: Vec<[f32; 4]> = serde_json::from_value(a.get("regions").cloned().ok_or("ماكو إطارات")?).map_err(|e| format!("{e}"))?;
                let keys: Vec<[f32; 2]> = serde_json::from_value(a.get("keys").cloned().ok_or("ماكو توقيت")?).map_err(|e| format!("{e}"))?;
                if regions.is_empty() || keys.iter().any(|k| k[1] < 0.0 || k[1] as usize >= regions.len()) { return Err("إطارات الفيديو غير صالحة".into()); }
                self.edit(|d| {
                    let (w, h) = (d.width as f32, d.height as f32);
                    let l = d.layers.iter_mut().find(|l| l.id == id).ok_or("الطبقة غير موجودة")?;
                    let im = l.image.as_mut().ok_or("الطبقة مو صورة")?;
                    let (rw, rh) = (regions[0][2].max(1.0), regions[0][3].max(1.0));
                    let k = (w / rw).min(h / rh);
                    im.sx = k; im.sy = k; im.regions = regions;
                    d.tracks.retain(|t| !(t.target == Target::Layer(id) && t.channel == Channel::Frame));
                    d.tracks.push(Track { target: Target::Layer(id), channel: Channel::Frame,
                        keys: keys.iter().map(|k| Key { frame: k[0], value: k[1], interp: Interp::Step }).collect() });
                    Ok(Value::Null)
                })
            })(),
            _ => return None,
        })
    }
}
