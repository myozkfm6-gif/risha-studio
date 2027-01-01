//! نواة ريشة: نموذج المشروع، ناقل الأوامر والتراجع، الهيكل العظمي، الخط الزمني، الحفظ.
//! الواجهة (Kotlin) تتعامل معها عبر واجهة ضيقة: `call(method, json)` + دوال قوائم الرسم.
use crate::geom::Fcmp;
pub mod live;
pub mod acting;
pub mod anim;
pub mod autorig;
pub mod bodies;
pub mod bone_view;
pub mod free;
pub mod kit;
pub mod limbs;
pub mod foot_lock;
pub mod cleanup;
pub mod plus;
pub mod pro;
pub mod production;
mod plus_api;
pub mod cast;
pub mod character;
pub mod check;
pub mod command;
pub mod control;
pub mod control_gen;
pub mod gait;
pub mod geom;
pub mod expr;
pub mod io;
pub mod import;
pub mod intel;
pub mod face;
pub mod facing;
pub mod gaze;
pub mod perform;
pub mod fx;
pub mod model;
pub mod raster;
pub mod presets;
pub mod compose;
pub mod exchange;
pub mod moho_bones;
pub mod moho_lua;
pub mod render;
pub mod rig;
pub mod smart;
pub mod sfx;
pub mod wardrobe;
pub mod drawing;
pub mod hands;
pub mod joints;
pub mod turnaround;
pub mod stage;
pub mod speech;
pub mod drawers;
mod rig_api;
pub mod weights;
pub mod stroke;
pub mod text;
pub mod strokeops;
pub mod studio_tools;
pub mod moho_extras;
pub mod more;
pub mod gltf;

use command::{Command, History};
use model::*;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct Engine {
    pub doc: Document,
    pub assets: HashMap<Id, Vec<u8>>,
    pub history: History,
    pub revision: u64,
    pub saved_revision: u64,
    /// حالة العصا قبل السحب الحي (القيمة + مساراتها) حتى يُسجَّل الإفلات كأمر واحد قابل للتراجع.
    pub(crate) drag_origin: Option<(Id, [f32; 2], Vec<Track>)>,
    /// للفيديو المسرّع (تايم لابس): يعرض بس الخطوط الي رقمها ≤ هالرقم. مؤقت، ما ينحفظ.
    pub reveal: Option<Id>,
    /// الي يحرك الشخصية من الكاميرا أو المايك، بين start و stop.
    pub(crate) performers: Vec<perform::Performer>,
    /// طبقة الحركة المفعّلة للتسجيل (حالة واجهة، ما تنحفظ).
    pub active_layer: Option<Id>,
}

fn f(v: &Value, k: &str) -> Result<f32, String> {
    v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).ok_or(format!("حقل ناقص: {k}"))
}
fn u(v: &Value, k: &str) -> Result<u64, String> {
    v.get(k).and_then(|x| x.as_u64()).ok_or(format!("حقل ناقص: {k}"))
}

/// أرقام خيالية (إطار رقم مليار مثلاً) من ملف أو وكيل تحجز ذاكرة الجهاز كلها وتوگف التطبيق: تنرفض قبل ما نبدي.
fn sane(method: &str, a: &Value) -> Result<(), String> {
    // هنا «من/إلى» ألوان أو أرقام عظام مو إطارات
    if matches!(method, "swap_color" | "weight_copy") { return Ok(()); }
    let Some(o) = a.as_object() else { return Ok(()) };
    for (k, v) in o {
        let Some(x) = v.as_f64() else { continue };
        let top = match k.as_str() {
            "from" | "to" | "frame" | "start" | "at" | "end" | "frames" | "len" | "samples" | "count" | "n" | "repeat" | "steps" | "copies" | "width" | "height" | "every" | "cycle" => 100_000.0,
            "iterations" | "passes" | "cols" | "rows" | "segments" | "sides" | "parts" | "levels" | "size" | "secs" | "seconds" | "slot" | "index" | "step" => 10_000.0,
            _ if v.is_f64() => 1e7,
            _ => continue,
        };
        if x.abs() > top { return Err(format!("القيمة «{k}» كبيرة كلش ({x})")); }
    }
    Ok(())
}

impl Engine {
    /// قائمة الرسم ويا مراعاة التايم لابس.
    pub fn draw_list(&self, frame: f32, only: Option<Id>) -> Vec<f32> {
        match self.reveal {
            None => render::draw_list(&self.doc, frame, only),
            Some(max) => {
                let mut d = self.doc.clone();
                for l in d.layers.iter_mut() { for c in l.cells.iter_mut() { c.strokes.retain(|s| s.id <= max); } }
                render::draw_list(&d, frame, only)
            }
        }
    }

    pub fn new(doc: Document) -> Engine {
        Engine { doc, assets: HashMap::new(), history: History::default(), revision: 0, saved_revision: 0, drag_origin: None, reveal: None, performers: vec![], active_layer: None }
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<(Engine, Vec<String>), String> {
        let l = io::decode(bytes)?;
        let mut e = Engine::new(l.doc);
        e.assets = l.assets;
        Ok((e, l.warnings))
    }

    pub fn exec(&mut self, cmd: Command) -> Result<Value, String> {
        let cmd = match self.active_layer { Some(s) => pro::route_keys(&self.doc, s, cmd), None => cmd };
        if matches!(cmd, Command::SetKey { .. } | Command::RemoveKey { .. } | Command::ReplaceTracks { .. }) && more::read(&self.doc).locked_time { return Err(more::LOCKED.into()); }
        let r = self.history.exec(&mut self.doc, cmd)?;
        self.revision += 1;
        Ok(r)
    }

    pub fn add_asset(&mut self, name: &str, mime: &str, w: u32, h: u32, bytes: Vec<u8>) -> Id {
        // نفس البيانات؟ نعيد استخدامها
        if let Some((id, _)) = self.assets.iter().find(|(_, b)| **b == bytes) {
            return *id;
        }
        let id = self.doc.alloc();
        self.doc.assets.push(AssetRef { id, name: name.into(), mime: mime.into(), width: w, height: h });
        self.assets.insert(id, bytes);
        self.revision += 1;
        id
    }

    /// ملخص الواجهة: القوائم الكبيرة (طبقات، عظام، مفاتيح، بيانات) تنرسل بس إذا تغيرت عن بصمتها السابقة `a.have`.
    pub fn summary_ui(&self, a: &Value) -> Value {
        struct Fp(std::collections::hash_map::DefaultHasher);
        impl std::io::Write for Fp {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { std::hash::Hasher::write(&mut self.0, b); Ok(b.len()) }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        fn fp(v: &impl serde::Serialize) -> String {
            let mut w = std::io::BufWriter::with_capacity(4096, Fp(Default::default()));
            let _ = serde_json::to_writer(&mut w, v);
            let h = match w.into_inner() { Ok(f) => std::hash::Hasher::finish(&f.0), Err(_) => 0 };
            format!("{h:x}")
        }
        let d = &self.doc;
        let mut o = json!({
            "name": d.name, "width": d.width, "height": d.height, "fps": d.fps, "frames": d.frames,
            "background": d.background, "dirty": self.revision != self.saved_revision,
            "can_undo": !self.history.undo.is_empty() || self.history.txn.as_ref().map_or(false, |t| !t.is_empty()),
            "can_redo": !self.history.redo.is_empty(),
        });
        let print = [
            ("layers", fp(&d.layers.iter().map(|l| ((l.id, &l.name, &l.kind, l.visible, l.locked, l.opacity, &l.blend, l.bone), (l.clip, l.clip_invert, &l.symbol_of, &l.parents, l.z3d),
                l.cells.iter().map(|c| (c.frame, c.strokes.len())).collect::<Vec<_>>(), l.image.as_ref().map(|i| i.asset))).collect::<Vec<_>>())),
            ("bones", fp(&d.bones.iter().map(|b| (b.id, &b.name, b.parent, b.length, b.color)).collect::<Vec<_>>())),
            ("tracks", fp(&d.tracks.iter().map(|t| (&t.target, &t.channel, t.keys.iter().map(|k| k.frame).collect::<Vec<_>>())).collect::<Vec<_>>())),
            ("meta", fp(&d.meta)),
        ];
        for (k, h) in print {
            if a["have"][k].as_str() != Some(h.as_str()) { o[k] = self.summary_part(k); }
            o["have"][k] = json!(h);
        }
        o
    }

    fn summary_part(&self, part: &str) -> Value {
        let d = &self.doc;
        match part {
            "layers" => json!(d.layers.iter().map(|l| json!({
                "id": l.id, "name": l.name, "kind": l.kind, "visible": l.visible, "locked": l.locked,
                "opacity": l.opacity, "blend": l.blend, "bone": l.bone, "clip": l.clip, "clip_invert": l.clip_invert, "symbol_of": l.symbol_of, "parents": l.parents, "z3d": l.z3d, "part": l.part,
                "cells": l.cells.iter().map(|c| json!([c.frame, c.strokes.len()])).collect::<Vec<_>>(),
                "asset": l.image.as_ref().map(|i| i.asset),
            })).collect::<Vec<_>>()),
            "bones" => json!(d.bones.iter().map(|b| json!({"id": b.id, "name": b.name, "parent": b.parent, "length": b.length, "color": b.color})).collect::<Vec<_>>()),
            "tracks" => json!(d.tracks.iter().map(|t| json!({"target": t.target, "channel": t.channel,
                "keys": t.keys.iter().map(|k| k.frame).collect::<Vec<_>>()})).collect::<Vec<_>>()),
            _ => json!(d.meta),
        }
    }

    pub fn summary(&self) -> Value {
        let d = &self.doc;
        json!({
            "name": d.name, "width": d.width, "height": d.height, "fps": d.fps, "frames": d.frames,
            "background": d.background, "revision": self.revision, "dirty": self.revision != self.saved_revision,
            "can_undo": !self.history.undo.is_empty() || self.history.txn.as_ref().map_or(false, |t| !t.is_empty()),
            "can_redo": !self.history.redo.is_empty(),
            "layers": self.summary_part("layers"), "bones": self.summary_part("bones"), "tracks": self.summary_part("tracks"),
            "ik": d.ik_chains,
            "smart": d.smart_bones.iter().map(|s| json!({"bone": s.bone, "name": s.name,
                "t_max": s.curve.iter().map(|c| c[1]).fold(0.0f32, f32::max)})).collect::<Vec<_>>(),
            "switches": d.switches.iter().map(|s| json!({"id": s.id, "name": s.name,
                "options": s.options.iter().map(|o| o.name.clone()).collect::<Vec<_>>(), "keys": s.keys, "default": s.default})).collect::<Vec<_>>(),
            "fx": d.fx,
            "camera": d.camera,
            "assets": d.assets,
            "meta": d.meta,
        })
    }

    /// واجهة JSON عامة.
    pub fn call(&mut self, method: &str, a: &Value) -> Result<Value, String> {
        sane(method, a)?;
        match method {
            "exec" => {
                let cmd: Command = serde_json::from_value(a.clone()).map_err(|e| format!("أمر غير صالح: {e}"))?;
                self.exec(cmd)
            }
            "undo" => {
                let r = self.history.undo(&mut self.doc)?;
                self.revision += 1;
                Ok(json!(r))
            }
            "redo" => {
                let r = self.history.redo(&mut self.doc)?;
                self.revision += 1;
                Ok(json!(r))
            }
            "begin" => {
                self.history.begin();
                Ok(Value::Null)
            }
            "commit" => {
                self.history.commit();
                Ok(Value::Null)
            }
            "rollback" => {
                self.history.rollback(&mut self.doc);
                self.revision += 1;
                Ok(Value::Null)
            }
            "summary_ui" => Ok(self.summary_ui(a)),
            "summary" => Ok(self.summary()),
            // يختار خيار طبقة تبديل من هذا الإطار (مثل لوحة «تبديل الإيد» بموهو)
            "switch_set" => {
                let id = a.get("id").and_then(|v| v.as_u64()).ok_or("id")? as Id;
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as u32;
                let opt = a.get("option").and_then(|v| v.as_u64()).ok_or("option")? as u32;
                let sw = self.doc.switches.iter().find(|s| s.id == id).ok_or("طبقة التبديل مو موجودة")?;
                if opt as usize >= sw.options.len() { return Err("خيار مو موجود".into()); }
                let mut keys: Vec<[u32; 2]> = sw.keys.iter().filter(|k| k[0] != frame).cloned().collect();
                keys.push([frame, opt]);
                self.exec(Command::SetSwitchKeys { id, keys })
            }
            // قائمة عظام التحكم الذكية وطبقات التبديل (للوحة بالتطبيق)
            "smart_list" => {
                let d = &self.doc;
                Ok(json!({
                    "smart": d.smart_bones.iter().map(|s| json!({"bone": s.bone, "name": s.name})).collect::<Vec<_>>(),
                    "switches": d.switches.iter().map(|s| json!({"id": s.id, "name": s.name,
                        "options": s.options.iter().map(|o| o.name.clone()).collect::<Vec<_>>()})).collect::<Vec<_>>(),
                }))
            }
            // عظمة ذكية لقيمة معيّنة (0..1 من مداها): يدوّر العظمة المحركة ويحط مفتاح بهالإطار
            "smart_set" => {
                let i = a.get("index").and_then(|v| v.as_u64()).ok_or("index")? as usize;
                let sb = self.doc.smart_bones.get(i).ok_or("العظمة الذكية مو موجودة")?.clone();
                let u = a.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                let tmax = sb.curve.iter().map(|c| c[1]).fold(0.0f32, f32::max);
                let ang = smart::angle_of(&sb.curve, u * tmax).ok_or("منحنى العظمة فاضي")?;
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0) as f32;
                self.exec(Command::SetKey { target: Target::Bone(sb.bone), channel: Channel::Rot, frame, value: ang, interp: Interp::Linear })
            }
            // قيمة كل عظمة ذكية الحالية (0..1) بإطار معيّن
            "smart_state" => {
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let p = anim::evaluate_keys(&self.doc, frame);
                Ok(json!(self.doc.smart_bones.iter().map(|s| {
                    let tmax = s.curve.iter().map(|c| c[1]).fold(0.0f32, f32::max).max(1e-6);
                    self.doc.bone_index(s.bone).map_or(0.0, |bi| smart::time_of(&s.curve, p.locals[bi].rot) / tmax)
                }).collect::<Vec<_>>()))
            }
            // الخيار الظاهر بكل طبقة تبديل بإطار معيّن (يشمل أثر العظام الذكية)
            "switch_state" => {
                let frame = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let p = anim::evaluate(&self.doc, frame);
                Ok(json!(p.switch_sel))
            }
            "fx_presets" => Ok(json!({"particles": fx::PRESETS})),
            // يضيف نوابض تلقائية للذيل والأذن والشعر والملابس حسب أسماء العظام وأجزائها.
            "limb_weight" => {
                let mut list = self.doc.fx.clone();
                let mut added = 0;
                for (i, (_, role)) in presets::bone_roles(&self.doc).iter().enumerate() {
                    let stiffness = match role.as_str() { "forearm_l" | "forearm_r" => 0.28, "head" => 0.4, _ => continue };
                    let bone = self.doc.bones[i].id;
                    if list.iter().any(|f| matches!(f, fx::Fx::Spring { bone: b, .. } if *b == bone)) { continue; }
                    list.push(fx::Fx::Spring { id: 0, bone, stiffness, damping: 0.55, gravity: 0.0, wind: 0.0, influence: 0.6, collide: false });
                    added += 1;
                }
                if added > 0 {
                    let camera = self.doc.camera.clone();
                    self.exec(Command::ReplaceFx { fx: list, camera })?;
                }
                Ok(json!({"added": added}))
            }
            "auto_physics" => {
                let mut list = self.doc.fx.clone();
                let mut added = 0;
                for b in &self.doc.bones {
                    let key = format!("{} {}", b.part.clone().unwrap_or_default(), b.name).to_lowercase();
                    let hit = ["tail", "ذيل", "ear", "اذن", "أذن", "hair", "شعر", "cloth", "cape", "skirt", "dress", "scarf", "coat", "braid", "ponytail", "ملابس", "عباية", "ثوب", "تنورة", "شال", "ضفيرة", "antenna", "قرن", "mane", "عرف"]
                        .iter()
                        .any(|k| key.contains(k));
                    if !hit || list.iter().any(|f| matches!(f, fx::Fx::Spring { bone, .. } if *bone == b.id)) {
                        continue;
                    }
                    let (stiffness, damping, gravity) = fx::spring_preset(&key);
                    list.push(fx::Fx::Spring { id: 0, bone: b.id, stiffness, damping, gravity, wind: 0.0, influence: 1.0, collide: true });
                    added += 1;
                }
                if added > 0 {
                    let camera = self.doc.camera.clone();
                    self.exec(Command::ReplaceFx { fx: list, camera })?;
                }
                Ok(json!({"added": added}))
            }
            "doc" => serde_json::to_value(&self.doc).map_err(|e| e.to_string()),
            "layer" => { let id = u(a, "id")?; serde_json::to_value(self.doc.layer(id).ok_or("الطبقة غير موجودة")?).map_err(|e| e.to_string()) }
            "strokes" => {
                let layer = u(a, "layer")?;
                let ids: Vec<Id> = serde_json::from_value(a.get("ids").cloned().unwrap_or(json!([]))).unwrap_or_default();
                let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                let all: Vec<&Stroke> = l.cells.iter().flat_map(|c| c.strokes.iter()).filter(|s| ids.contains(&s.id)).collect();
                serde_json::to_value(all).map_err(|e| e.to_string())
            }
            "pick" => {
                let r = render::pick(&self.doc, f(a, "frame")?, f(a, "x")?, f(a, "y")?, f(a, "tol").unwrap_or(8.0), true);
                Ok(match r {
                    Some((l, s)) => json!({"layer": l, "stroke": s}),
                    None => Value::Null,
                })
            }
            "lasso" => {
                let poly: Vec<(f32, f32)> = serde_json::from_value(a.get("poly").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                Ok(json!(render::lasso(&self.doc, f(a, "frame")?, u(a, "layer")?, &poly)))
            }
            "bbox" => {
                let ids: Vec<Id> = serde_json::from_value(a.get("ids").cloned().unwrap_or(json!([]))).unwrap_or_default();
                Ok(match render::shown_bbox(&self.doc, f(a, "frame")?, u(a, "layer")?, &ids) {
                    Some(b) => json!([b.0, b.1, b.2, b.3]),
                    None => Value::Null,
                })
            }
            // الحدود الظاهرة فعلاً: خطوط أو صورة أو مجسم، بعد العظام والحركة والثني
            "layer_box" => {
                let l = u(a, "layer")?;
                if self.doc.layer(l).is_none() { return Err("الطبقة غير موجودة".into()); }
                Ok(render::list_bounds(&render::draw_cast(&self.doc, f(a, "frame")?, &[l].into_iter().collect())).map_or(Value::Null, |b| json!(b)))
            }
            "mesh_bind" => self.mesh_bind(&a),
            "mesh_rigid" => self.mesh_rigid(&a),
            "mesh_clear" => {
                let id = u(&a, "layer")?;
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                if let Some(img) = l.image.as_mut() { img.mesh = None; }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "lattice_add" => {
                let id = u(&a, "layer")?;
                let frame = f(&a, "frame").unwrap_or(0.0);
                let cols = a.get("cols").and_then(|v| v.as_u64()).unwrap_or(3).clamp(2, 8) as u32;
                let rows = a.get("rows").and_then(|v| v.as_u64()).unwrap_or(3).clamp(2, 8) as u32;
                let (x0, y0, x1, y1) = render::strokes_bbox(&self.doc, frame, id, &[]).ok_or("الطبقة فارغة: ارسم شي أول")?;
                let pad = ((x1 - x0).max(y1 - y0) * 0.06).max(6.0);
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                l.lattice = Some(Lattice { x: x0 - pad, y: y0 - pad, w: x1 - x0 + 2.0 * pad, h: y1 - y0 + 2.0 * pad, cols, rows, keys: vec![], strength: None });
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "lattice_clear" => {
                let id = u(&a, "layer")?;
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                l.lattice = None;
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "lattice_points" => {
                let id = u(&a, "layer")?;
                let frame = f(&a, "frame").unwrap_or(0.0);
                let l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?;
                let Some(lt) = &l.lattice else { return Ok(Value::Null) };
                let offs = lt.offsets_at(frame);
                let pts: Vec<[f32; 2]> = (0..lt.count()).map(|i| { let (x, y) = lt.rest_point(i); [x + offs[i][0], y + offs[i][1]] }).collect();
                let keyed = lt.keys.iter().any(|k| (k.frame - frame.round()).abs() < 1e-4);
                Ok(json!({"cols": lt.cols, "rows": lt.rows, "points": pts, "keyed": keyed}))
            }
            "lattice_move" => {
                // يحرك نقطة (index) بمقدار dx,dy ويسجّل مفتاح بالإطار.
                let id = u(&a, "layer")?;
                let frame = f(&a, "frame").unwrap_or(0.0).max(0.0).round();
                let idx = u(&a, "index")? as usize;
                let (dx, dy) = (f(&a, "dx")?, f(&a, "dy")?);
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                let lt = l.lattice.as_mut().ok_or("ماكو شبكة تشويه بهالطبقة")?;
                if idx >= lt.count() { return Err("نقطة غير موجودة".into()); }
                // أول مفتاح بعد الإطار 0: نثبّت الراحة عند 0 حتى تبين الحركة بينهم
                if lt.keys.is_empty() && frame > 0.0 { lt.keys.push(LatticeKey { frame: 0.0, offs: vec![[0.0; 2]; lt.count()] }); }
                let mut offs = lt.offsets_at(frame);
                offs[idx][0] += dx; offs[idx][1] += dy;
                match lt.keys.iter_mut().find(|k| (k.frame - frame).abs() < 1e-4) {
                    Some(k) => k.offs = offs,
                    None => { lt.keys.push(LatticeKey { frame, offs }); lt.keys.sort_by(|a, b| a.frame.total_cmp(&b.frame)); }
                }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "lattice_reset_key" => {
                let id = u(&a, "layer")?;
                let frame = f(&a, "frame").unwrap_or(0.0).max(0.0).round();
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                let lt = l.lattice.as_mut().ok_or("ماكو شبكة تشويه بهالطبقة")?;
                lt.keys.retain(|k| (k.frame - frame).abs() > 1e-4);
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "cleanup_scan" => {
                // صورة رسم ممسوح (طبقة صورة) → خطوط فكتور نظيفة بطبقة رسم جديدة فوقها.
                let src = u(&a, "layer")?;
                let thr = f(&a, "threshold").unwrap_or(0.55).clamp(0.05, 0.95);
                let min_len = f(&a, "min_len").unwrap_or(6.0).max(1.0);
                let color = a.get("color").and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(0xFF1E1A22);
                let frame = f(&a, "frame").unwrap_or(0.0).max(0.0).round() as u32;
                let l = self.doc.layer(src).ok_or("الطبقة غير موجودة")?.clone();
                let img = l.image.as_ref().ok_or("اختار طبقة صورة (الرسم الممسوح)")?;
                let bytes = self.assets.get(&img.asset).ok_or("الصورة غير موجودة")?;
                let rgba = raster::decode_png(bytes).ok_or("ما كدرت أقرا الصورة")?;
                let reg = img.regions.get(img.region as usize).copied().unwrap_or([0.0, 0.0, rgba.w as f32, rgba.h as f32]);
                let (rx, ry, rw, rh) = (reg[0].max(0.0) as usize, reg[1].max(0.0) as usize, reg[2] as usize, reg[3] as usize);
                let k = ((rw.max(rh) as f32 / 1200.0).ceil() as usize).max(1);
                let (w, h) = (rw / k, rh / k);
                if w < 4 || h < 4 { return Err("الصورة صغيرة كلش".into()); }
                let mut ink = vec![false; w * h];
                for y in 0..h { for x in 0..w {
                    let (mut lum, mut n) = (0.0f32, 0.0f32);
                    for yy in 0..k { for xx in 0..k {
                        let (px, py) = (rx + x * k + xx, ry + y * k + yy);
                        if px >= rgba.w as usize || py >= rgba.h as usize { continue; }
                        let o = (py * rgba.w as usize + px) * 4;
                        let al = rgba.px[o + 3] as f32 / 255.0;
                        let v = (0.299 * rgba.px[o] as f32 + 0.587 * rgba.px[o + 1] as f32 + 0.114 * rgba.px[o + 2] as f32) / 255.0;
                        lum += v * al + (1.0 - al); n += 1.0;
                    } }
                    ink[y * w + x] = n > 0.0 && lum / n < thr;
                } }
                let paths = cleanup::centerlines(&ink, w, h, min_len / k as f32);
                if paths.is_empty() { return Err("ما لكيت خطوط: جرّب ترفع العتبة".into()); }
                // من بكسل الصورة لإحداثيات المشهد (مكان الصورة وحجمها ودورانها)
                let (c, sn) = (img.rot.cos(), img.rot.sin());
                let to_doc = |px: f32, py: f32| {
                    let (lx, ly) = ((px * k as f32 - rw as f32 / 2.0) * img.sx, (py * k as f32 - rh as f32 / 2.0) * img.sy);
                    (img.x + lx * c - ly * sn, img.y + lx * sn + ly * c)
                };
                let scale = (k as f32) * (img.sx.abs() + img.sy.abs()) / 2.0;
                let strokes: Vec<Stroke> = paths.iter().map(|(p, wd)| Stroke { id: 0, color, width: (wd * scale).max(1.0), brush: Brush::Marker, opacity: 1.0,
                    points: p.iter().map(|&(x, y)| { let (dx, dy) = to_doc(x, y); Pt { x: dx, y: dy, p: 1.0 } }).collect(), fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }).collect();
                let n = strokes.len();
                let idx = self.doc.layer_index(src).map(|i| i + 1).unwrap_or(self.doc.layers.len());
                let id = self.doc.alloc();
                let nl = Layer::new_draw(id, &format!("{} (منظّف)", l.name));
                self.exec(Command::Batch { cmds: vec![Command::InsertLayer { index: idx, layer: nl }, Command::AddStrokes { layer: id, frame, strokes }] })?;
                Ok(json!({"layer": id, "strokes": n}))
            }
            "set_line_mods" => {
                let id = u(&a, "layer")?;
                let mods: Vec<LineMod> = serde_json::from_value(a.get("mods").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
                l.line_mods = mods;
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "set_gradient" => self.set_gradient(&a),
            "sculpt" => self.sculpt(a),
            "inbetween" => {
                // رسومات وسيطة بين خليتين مرسومتين (from وto) بكل إطار بينهم أو كل step إطار
                let layer = u(a, "layer")?;
                let (fa, fb) = (u(a, "from")? as u32, u(a, "to")? as u32);
                if fb <= fa + 1 { return Err("لازم يكون بين الرسمتين إطار فارغ واحد على الأقل".into()); }
                let step = a.get("step").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32;
                let ease: Interp = a.get("ease").cloned().map(serde_json::from_value).transpose().map_err(|e| format!("{e}"))?.unwrap_or(Interp::Linear);
                let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                if l.locked { return Err("الطبقة مقفلة".into()); }
                let ca = l.cells.iter().find(|c| c.frame == fa).ok_or("ماكو رسمة بإطار البداية")?.strokes.clone();
                let cb = l.cells.iter().find(|c| c.frame == fb).ok_or("ماكو رسمة بإطار النهاية")?.strokes.clone();
                if ca.is_empty() || cb.is_empty() { return Err("الرسمتين لازم بيهن خطوط".into()); }
                let mut nl = l.clone();
                nl.cells.retain(|c| c.frame <= fa || c.frame >= fb);
                let mut f = fa + step;
                let mut made = 0;
                while f < fb {
                    let t = (f - fa) as f32 / (fb - fa) as f32;
                    let mut strokes = strokeops::inbetween(&ca, &cb, t, |x| anim::shape(ease, x));
                    for s in strokes.iter_mut() { s.id = self.doc.alloc(); }
                    nl.cells.push(Cell { frame: f, strokes });
                    made += 1;
                    f += step;
                }
                nl.cells.sort_by_key(|c| c.frame);
                self.exec(Command::ReplaceLayer { layer: nl })?;
                Ok(json!(made))
            }
            "spacing_chart" => {
                // مساعد المسافات (مخطط التوقيت): وين تنحط كل رسمة وسيطة بين الرسمتين (0 = البداية، 1 = النهاية)
                let (fa, fb) = (u(a, "from")? as u32, u(a, "to")? as u32);
                if fb <= fa { return Err("النهاية لازم بعد البداية".into()); }
                let step = a.get("step").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32;
                let ease: Interp = a.get("ease").cloned().map(serde_json::from_value).transpose().map_err(|e| format!("{e}"))?.unwrap_or(Interp::Linear);
                let mut out = vec![];
                let mut fr = fa + step;
                while fr < fb { let t = (fr - fa) as f32 / (fb - fa) as f32; out.push(json!({"frame": fr, "t": anim::shape(ease, t)})); fr += step; }
                Ok(json!(out))
            }
            "cut_stroke" => self.cut_stroke(a),
            "trim_stroke" => {
                // قص الزايد: نلمس جزء خط بين تقاطعين فينمسح هذا الجزء بس
                let layer = u(a, "layer")?;
                let fr = f(a, "frame")?;
                let (cf, strokes) = self.edit_cell(layer, fr)?;
                let (x, y, tol) = (f(a, "x")?, f(a, "y")?, f(a, "tol").unwrap_or(12.0));
                let cand = strokes.iter().filter(|s| s.skin.is_none() && s.fill.is_none() && s.points.len() >= 2)
                    .map(|s| (s.points.windows(2).map(|w| geom::seg_dist2(x, y, w[0].x, w[0].y, w[1].x, w[1].y).0).fold(f32::MAX, f32::min), s))
                    .filter(|(d, s)| d.sqrt() <= tol + s.width * 0.5).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s.clone());
                let Some(s) = cand else { return Err("ماكو خط قريب من اللمسة".into()) };
                let others: Vec<Vec<(f32, f32)>> = strokes.iter().filter(|o| o.id != s.id).map(|o| { let mut v: Vec<(f32, f32)> = o.points.iter().map(|p| (p.x, p.y)).collect(); if o.closed && v.len() > 2 { v.push(v[0]); } v }).collect();
                let parts = strokeops::trim(&s.points, &others, x, y).ok_or("الخط قصير")?;
                let idx = strokes.iter().position(|t| t.id == s.id).unwrap_or(0);
                let items: Vec<(u32, usize, Stroke)> = parts.into_iter().enumerate().map(|(k, points)| (cf, idx + k, Stroke { id: self.doc.alloc(), points, closed: false, ..s.clone() })).collect();
                let n = items.len();
                self.exec(Command::Batch { cmds: vec![Command::RemoveStrokes { layer, ids: vec![s.id] }, Command::RestoreStrokes { layer, items }] })?;
                Ok(json!(n))
            }
            "shape_boolean" => self.shape_boolean(a),
            "speed_lines" => {
                // خطوط السرعة والتركيز (مثل المانغا): radial = خطوط نحو نقطة، parallel = خطوط متوازية باتجاه
                let layer = u(a, "layer")?;
                let fr = f(a, "frame")?;
                let (cx, cy) = (f(a, "x")?, f(a, "y")?);
                let kind = a.get("kind").and_then(|v| v.as_str()).unwrap_or("radial");
                let count = a.get("count").and_then(|v| v.as_u64()).unwrap_or(60).clamp(4, 400) as usize;
                let width = a.get("width").and_then(|v| v.as_f64()).unwrap_or(4.0) as f32;
                let color = a.get("color").and_then(|v| v.as_u64()).unwrap_or(0xFF000000) as u32;
                let inner = a.get("inner").and_then(|v| v.as_f64()).unwrap_or(0.35) as f32; // نسبة الفراغ بالنص
                let angle = (a.get("angle").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32).to_radians();
                let (w, h) = (self.doc.width as f32, self.doc.height as f32);
                let reach = (w * w + h * h).sqrt();
                let mut seed: u32 = 0x9E37_79B9 ^ (count as u32).wrapping_mul(2654435761);
                let mut rnd = || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as f32 / u32::MAX as f32 };
                let mut strokes = vec![];
                for i in 0..count {
                    let (pts, wd) = if kind == "parallel" {
                        // خطوط متوازية بطول عشوائي على عرض الصفحة
                        let (dx, dy) = (angle.cos(), angle.sin());
                        let (nx, ny) = (-dy, dx);
                        let off = (i as f32 / count as f32 - 0.5) * reach + (rnd() - 0.5) * reach / count as f32;
                        let len = reach * (0.15 + 0.35 * rnd());
                        let start = (rnd() - 0.5) * reach;
                        let (x0, y0) = (cx + nx * off + dx * start, cy + ny * off + dy * start);
                        (vec![(x0, y0), (x0 + dx * len, y0 + dy * len)], width * (0.4 + rnd()))
                    } else {
                        // خطوط تركيز: من برّه الصفحة نحو النقطة وتوقف قبلها
                        let t = (i as f32 + rnd() * 0.8) / count as f32 * std::f32::consts::TAU;
                        let r0 = reach * inner * (0.8 + 0.5 * rnd());
                        (vec![(cx + t.cos() * reach, cy + t.sin() * reach), (cx + t.cos() * r0, cy + t.sin() * r0)], width * (0.5 + 1.2 * rnd()))
                    };
                    // ضغط ينزل للطرف حتى الخط يرفع (مدبّب)
                    let n = 12;
                    let points: Vec<Pt> = (0..=n).map(|k| { let t = k as f32 / n as f32; Pt { x: pts[0].0 + (pts[1].0 - pts[0].0) * t, y: pts[0].1 + (pts[1].1 - pts[0].1) * t, p: (1.0 - t).max(0.05) } }).collect();
                    strokes.push(Stroke { id: 0, color, width: wd, brush: Brush::Pen, opacity: 1.0, points, fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
                }
                let n = strokes.len();
                let (cf, _) = self.edit_cell(layer, fr)?;
                self.exec(Command::AddStrokes { layer, frame: cf, strokes })?;
                Ok(json!(n))
            }
            "recognize_shape" => {
                // الخط الذكي: يرجع الشكل النظيف للنقاط المرسومة (بدون ما يغيّر المشروع)
                let pts: Vec<Pt> = serde_json::from_value(a.get("points").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                Ok(match strokeops::recognize_shape(&pts) {
                    Some((kind, p, closed)) => json!({"kind": kind, "points": p, "closed": closed}),
                    None => Value::Null,
                })
            }
            "move_strokes_to_layer" => {
                // تنقل الخطوط المحددة لطبقة ثانية بنفس الإطار (مثل Nemo)
                let (from, to) = (u(a, "layer")?, u(a, "to")?);
                if from == to { return Err("نفس الطبقة".into()); }
                let fr = f(a, "frame")?;
                let ids: Vec<Id> = serde_json::from_value(a.get("ids").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
                let (_, strokes) = self.edit_cell(from, fr)?;
                let picked: Vec<Stroke> = strokes.into_iter().filter(|s| ids.contains(&s.id)).collect();
                if picked.is_empty() { return Err("ماكو خطوط محددة".into()); }
                let tl = self.doc.layer(to).ok_or("الطبقة الهدف غير موجودة")?;
                if tl.locked || tl.kind != LayerKind::Draw || tl.symbol_of.is_some() { return Err("الطبقة الهدف لازم طبقة رسم مفتوحة".into()); }
                let mut cmds = vec![Command::RemoveStrokes { layer: from, ids: picked.iter().map(|s| s.id).collect() }];
                let tf = fr.max(0.0) as u32;
                if Document::cell_index_at(tl, tf).map_or(true, |ci| tl.cells[ci].frame != tf) && !tl.cells.iter().any(|c| c.frame <= tf) {
                    cmds.push(Command::AddCell { layer: to, frame: tf, copy: false });
                }
                let cell_frame = self.doc.layer(to).and_then(|l| Document::cell_index_at(l, tf).map(|ci| l.cells[ci].frame)).unwrap_or(tf);
                cmds.push(Command::AddStrokes { layer: to, frame: cell_frame, strokes: picked.into_iter().map(|s| Stroke { id: 0, ..s }).collect() });
                let n = ids.len();
                self.exec(Command::Batch { cmds })?;
                Ok(json!(n))
            }
            "outline_stroke" => self.outline_stroke(a),
            "bucket_fill" => self.bucket_fill(a),
            "erase" => { let only: Option<Vec<Id>> = a.get("only").and_then(|v| serde_json::from_value(v.clone()).ok()); self.erase(u(a, "layer")?, f(a, "frame")?, f(a, "x")?, f(a, "y")?, f(a, "r")?, only.filter(|v| !v.is_empty())) }
            "pose" => self.pose(a),
            "free_pose" => {
                let part = a.get("part").and_then(|v| v.as_str()).ok_or("الجزء ناقص")?;
                let cmds = free::pose(&self.doc, f(a, "frame")?, part, f(a, "x")?, f(a, "y")?, a.get("who").and_then(|v| v.as_str()))?;
                self.exec(Command::Batch { cmds })
            }
            "auto_rig" => self.auto_rig(a),
            "bone_view" => {
                let mut v = serde_json::to_value(bone_view::view(&self.doc, f(a, "frame")?)).unwrap_or_default();
                let shy = moho_extras::bone_flags(&self.doc).shy;
                if !shy.is_empty() {
                    for k in ["control", "live"] { if let Some(list) = v.get_mut(k).and_then(|x| x.as_array_mut()) { list.retain(|id| !id.as_u64().is_some_and(|i| shy.contains(&i))); } }
                }
                Ok(v)
            }
            "pick_bone" => {
                let ctx = render::frame_ctx(&self.doc, f(a, "frame")?);
                // [only]: ما تنلمس عظمة مخفية عن المستخدم
                let only: Option<std::collections::HashSet<u64>> = a.get("only").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect());
                Ok(match rig::pick_bone_of(&self.doc, &render::shown_world(&self.doc, &ctx), f(a, "x")?, f(a, "y")?, only.as_ref()) {
                    Some((i, d)) if d <= f(a, "tol").unwrap_or(30.0) => json!({"bone": self.doc.bones[i].id, "dist": d}),
                    _ => Value::Null,
                })
            }
            "add_bone_world" => {
                // عظمة من نقطتين بإحداثيات المشهد (وضع الراحة)، تُحوَّل لإحداثيات الأب
                let parent = a.get("parent").and_then(|v| v.as_u64());
                let (x0, y0, x1, y1) = (f(a, "x0")?, f(a, "y0")?, f(a, "x1")?, f(a, "y1")?);
                let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                if len < 2.0 {
                    return Err("العظمة قصيرة جداً".into());
                }
                let rest = rig::world(&self.doc, &rig::rest_locals(&self.doc));
                let pw = match parent {
                    Some(p) => rest[self.doc.bone_index(p).ok_or("العظمة الأب غير موجودة")?],
                    None => geom::Affine::IDENTITY,
                };
                let wm = geom::Affine::trs(x0, y0, (y1 - y0).atan2(x1 - x0), 1.0, 1.0);
                let l = pw.invert().unwrap_or_default().mul(&wm);
                let n = self.doc.bones.len() + 1;
                let name = a.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("عظمة {n}"));
                let palette = [0xFFFF8A1E_u32, 0xFFF43D4E, 0xFF9B2C7A, 0xFF2EA8E6, 0xFF5B124F];
                let bone = Bone { id: 0, name, parent, x: l.tx, y: l.ty, rot: l.angle(), sx: 1.0, sy: 1.0, length: len,
                    color: palette[n % palette.len()], limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None };
                self.exec(Command::AddBone { bone })
            }
            "audio" => Ok(json!(self.doc.audio)),
            "add_audio" => {
                // يضيف مقطع صوت من أصل موجود يبدي بإطار معيّن.
                let asset = u(a, "asset")?;
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("صوت").to_string();
                let start = a.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let mut clips = self.doc.audio.clone();
                clips.push(AudioClip { id: 0, asset, name, start, volume: 1.0, trim: 0.0, muted: false, ..Default::default() });
                self.exec(Command::SetAudio { clips })?;
                Ok(json!(self.doc.audio.last().map(|c| c.id)))
            }
            "set_audio" => {
                let clips: Vec<AudioClip> = serde_json::from_value(a.get("clips").cloned().unwrap_or(json!([]))).map_err(|e| format!("مقاطع صوت غير صالحة: {e}"))?;
                self.exec(Command::SetAudio { clips })
            }
            "add_image_layer" => {
                // طبقة صورة من أصل موجود: بنص اللوحة وتصغير حتى تلم بيها، فوق الطبقة المحددة أو بالأعلى.
                let asset = u(a, "asset")?;
                let ar = self.doc.assets.iter().find(|x| x.id == asset).ok_or("الصورة غير موجودة بالمشروع")?.clone();
                let (w, h) = (ar.width.max(1) as f32, ar.height.max(1) as f32);
                let fit = a.get("fit").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(0.9);
                let k = (self.doc.width as f32 * fit / w).min(self.doc.height as f32 * fit / h).min(1.0).max(0.01);
                let k = a.get("scale").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(k);
                let id = self.doc.alloc();
                let mut l = Layer::new_draw(id, a.get("name").and_then(|v| v.as_str()).unwrap_or(&ar.name));
                l.kind = LayerKind::Image;
                l.cells.clear();
                l.image = Some(ImagePart { asset, regions: vec![[0.0, 0.0, w, h]], region: 0,
                    x: a.get("x").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(self.doc.width as f32 / 2.0),
                    y: a.get("y").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(self.doc.height as f32 / 2.0), rot: 0.0, sx: k, sy: k, mesh: None });
                let index = a.get("index").and_then(|v| v.as_u64()).map(|v| v as usize).unwrap_or(self.doc.layers.len()).min(self.doc.layers.len());
                self.exec(Command::InsertLayer { index, layer: l })?;
                Ok(json!({"id": id, "scale": k}))
            }
            "bind_layer" => {
                // ربط كل خطوط الطبقة: auto=true أوزان تلقائية بعظمتين، false فك الربط
                let layer = u(a, "layer")?;
                let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
                let ids: Vec<Id> = l.cells.iter().flat_map(|c| c.strokes.iter().map(|s| s.id)).collect();
                if ids.is_empty() {
                    return Err("الطبقة فارغة: ارسم عليها أولاً".into());
                }
                let auto = a.get("auto").and_then(|v| v.as_bool()).unwrap_or(true);
                if auto && self.doc.bones.is_empty() {
                    return Err("أضف عظاماً أولاً".into());
                }
                let n = ids.len();
                self.exec(Command::BindStrokes { layer, ids, auto })?;
                Ok(json!(n))
            }
            "rename_bone" => {
                let mut b = self.doc.bone(u(a, "bone")?).ok_or("العظمة غير موجودة")?.clone();
                b.name = a.get("name").and_then(|v| v.as_str()).unwrap_or("").chars().take(60).collect();
                self.exec(Command::ReplaceBone { bone: b })
            }
            "ik_chain" => {
                // سلسلة IK من العظمة المختارة صعوداً بعدد عظام
                let tip = u(a, "bone")?;
                let n = a.get("length").and_then(|v| v.as_u64()).unwrap_or(2).clamp(2, 8) as usize;
                let mut chain = vec![tip];
                let mut cur = self.doc.bone(tip).ok_or("العظمة غير موجودة")?.parent;
                while chain.len() < n {
                    match cur {
                        Some(p) => { chain.push(p); cur = self.doc.bone(p).and_then(|b| b.parent); }
                        None => break,
                    }
                }
                if chain.len() < 2 {
                    return Err("العظمة تحتاج أباً حتى تصنع سلسلة IK".into());
                }
                chain.reverse();
                let mut chains: Vec<IkChain> = self.doc.ik_chains.iter().filter(|c| c.bones.last() != Some(&tip)).cloned().collect();
                let id = self.doc.next_id;
                let name = format!("IK {}", self.doc.bone(tip).map(|b| b.name.clone()).unwrap_or_default());
                chains.push(IkChain { id, name, bones: chain, bend: a.get("bend").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32 });
                self.doc.next_id += 1;
                self.exec(Command::ReplaceIk { chains })
            }
            "clear_bone_tracks" => {
                // يمسح حركة العظام القديمة (الطبقات والكاميرا تبقى) حتى الحركة الجديدة تبدي نظيفة،
                // بس يثبّت وضعية أول إطار (مكان الشخصية واتجاهها) حتى ما تقفز لمكان الرسم الأصلي
                let pose0 = crate::anim::evaluate_keys(&self.doc, 0.0);
                let mut tracks: Vec<Track> = vec![];
                let mut n = 0;
                for t in &self.doc.tracks {
                    match t.target {
                        Target::Bone(id) => {
                            n += 1;
                            let Some(bi) = self.doc.bone_index(id) else { continue };
                            let l = pose0.locals[bi];
                            let v = match t.channel { Channel::X => l.x, Channel::Y => l.y, Channel::Rot => l.rot, Channel::Sx => l.sx, Channel::Sy => l.sy, _ => continue };
                            tracks.push(Track { target: t.target, channel: t.channel, keys: vec![Key { frame: 0.0, value: v, interp: Interp::Linear }] });
                        }
                        _ => tracks.push(t.clone()),
                    }
                }
                if n > 0 { self.exec(Command::ReplaceTracks { tracks })?; }
                Ok(json!(n))
            }
            "lipsync" => {
                // مزامنة الفم: amps = علو الصوت لكل إطار (0..1). عظمة: يكبر طولها العمودي (sy). طبقة صورة: تتبدّل صورة الفم حسب العلو.
                let amps: Vec<f32> = serde_json::from_value(a.get("amps").cloned().ok_or("amps مطلوب")?).map_err(|e| format!("{e}"))?;
                if amps.is_empty() { return Err("الصوت فاضي".into()); }
                let start = a.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let gate = a.get("gate").and_then(|v| v.as_f64()).unwrap_or(0.08) as f32;
                let (target, channel, map): (Target, Channel, Box<dyn Fn(f32) -> f32>) = if let Some(b) = a.get("bone").and_then(|v| v.as_u64()) {
                    let bone = self.doc.bone(b).ok_or("العظمة غير موجودة")?;
                    let rest = bone.sy;
                    let amount = a.get("amount").and_then(|v| v.as_f64()).unwrap_or(1.2) as f32;
                    (Target::Bone(b), Channel::Sy, Box::new(move |x| rest * (1.0 + amount * x)))
                } else {
                    let lid = u(a, "layer")?;
                    let l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?;
                    let n = l.image.as_ref().map(|i| i.regions.len()).unwrap_or(0);
                    if n < 2 { return Err("طبقة الفم لازم تكون صورة بيها أكثر من شكل (مسكّر، نص، مفتوح)".into()); }
                    (Target::Layer(lid), Channel::Frame, Box::new(move |x| ((x * n as f32).floor()).min(n as f32 - 1.0)))
                };
                // تنعيم خفيف وبوابة للصمت
                let mut sm = vec![0.0f32; amps.len()];
                for i in 0..amps.len() { let v = if amps[i] < gate { 0.0 } else { amps[i] }; sm[i] = if i == 0 { v } else { sm[i - 1] * 0.35 + v * 0.65 }; }
                let mut tracks: Vec<Track> = self.doc.tracks.iter().filter(|t| !(t.target == target && t.channel == channel)).cloned().collect();
                let step = if channel == Channel::Frame { Interp::Step } else { Interp::Ease };
                let end = start + amps.len() as f32;
                let mut keys: Vec<Key> = self.doc.tracks.iter().find(|t| t.target == target && t.channel == channel)
                    .map(|t| t.keys.iter().filter(|k| k.frame < start || k.frame > end).cloned().collect()).unwrap_or_default();
                let mut last: Option<f32> = None;
                for (i, v) in sm.iter().enumerate() {
                    let val = map(v.clamp(0.0, 1.0));
                    if last.map_or(true, |l| (l - val).abs() > 1e-3) || i + 1 == sm.len() {
                        // مفتاح بالإطار السابق بنفس القيمة القديمة حتى الثبات ما يتحول لحركة بطيئة
                        if let (Some(l), true) = (last, i > 0) { if keys.last().map_or(true, |k| k.frame < start + i as f32 - 1.0) { keys.push(Key { frame: start + i as f32 - 1.0, value: l, interp: step }); } }
                        keys.push(Key { frame: start + i as f32, value: val, interp: step }); last = Some(val);
                    }
                }
                keys.push(Key { frame: end, value: map(0.0), interp: step });
                keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
                keys.dedup_by(|a, b| (a.frame - b.frame).abs() < 1e-4);
                let n = keys.len();
                tracks.push(Track { target, channel, keys });
                self.exec(Command::ReplaceTracks { tracks })?;
                Ok(json!(n))
            }
            // أفواه المشروع الي تكدر تحچي: اسمها وأي رسمة لكل صوت
            "speech_mouths" => {
                let show = [("open", speech::Mouth::Open), ("e", speech::Mouth::E), ("o", speech::Mouth::O), ("u", speech::Mouth::U), ("closed", speech::Mouth::Closed), ("f", speech::Mouth::F), ("l", speech::Mouth::L), ("etc", speech::Mouth::Etc)];
                let mut list: Vec<Value> = speech::mouth_sets(&self.doc).iter().map(|(id, m, named)| {
                    let s = self.doc.switches.iter().find(|s| s.id == *id).unwrap();
                    let shapes: serde_json::Map<String, Value> = show.iter().filter_map(|(k, v)| m.iter().find(|x| x.0 == *v).map(|x| (k.to_string(), json!(s.options[x.1 as usize].name)))).collect();
                    json!({"id": id, "name": s.name, "named": named, "shapes": shapes})
                }).collect();
                // فم يتحرك بقرص كلام: القياس من الرسمة نفسها
                list.extend(face::talk_dials(&self.doc, a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32).iter().map(|(id, _)| json!({"id": id, "name": self.doc.bone(*id).map(|b| b.name.clone()).unwrap_or_default(), "named": true, "dial": true, "shapes": {}})));
                Ok(json!(list))
            }
            // كلام مكتوب ← حركة فم. start إطار البداية، end اختياري (بدونه طول طبيعي)، amps علو تسجيل الصوت لكل إطار (اختياري)،
            // switch طبقة تبديل وحدة (بدونها كل أفواه الشخصية)، bone عظمة فك بدل التبديل.
            "speak" => {
                let args: speech::SpeakArgs = serde_json::from_value(a.clone()).map_err(|e| format!("طلب كلام غير صالح: {e}"))?;
                if speech::mouths(&args.text).is_empty() && args.amps.as_ref().map_or(true, |v| v.is_empty()) { return Err("اكتب الكلام أولاً".into()); }
                let who = a.get("who").and_then(|v| v.as_str().map(String::from).or_else(|| v.as_u64().map(|n| n.to_string())));
                let mut d = self.doc.clone();
                let (start, len) = speech::span(d.fps, &args);
                d.frames = d.frames.max(start + len + 1);
                let r = cast::on(&mut d, who.as_deref(), |d| speech::speak(d, &args))?;
                d.frames = d.frames.max(r.end + 1);
                self.commit_doc(d)?;
                Ok(serde_json::to_value(r).unwrap())
            }
            "save_pose" => {
                // مكتبة الوضعيات: نخزن قيم كل العظام بهالإطار باسم
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("وضعية").to_string();
                let pose = anim::evaluate_keys(&self.doc, f(a, "frame")?);
                // [bones] موجودة = وضعية شخصية وحدة بس
                let only: Option<Vec<u64>> = a.get("bones").and_then(|v| serde_json::from_value(v.clone()).ok());
                let bones: Vec<Value> = self.doc.bones.iter().enumerate().filter(|(_, b)| only.as_ref().map_or(true, |o| o.contains(&b.id)))
                    .map(|(i, b)| { let l = &pose.locals[i]; json!([b.id, l.x, l.y, l.rot, l.sx, l.sy]) }).collect();
                let mut lib = self.library("pose_library");
                lib.push(json!({"name": name, "bones": bones}));
                self.set_library("pose_library", &lib);
                Ok(json!(lib.len() - 1))
            }
            "strips" => Ok(json!(self.doc.strips.iter().map(|s| json!({"lane": s.lane.unwrap_or(0), "fade_in": s.fade_in.unwrap_or(0.0), "fade_out": s.fade_out.unwrap_or(0.0), "layer": s.layer, "id": s.id, "name": s.name, "start": s.start, "length": s.length,
                "repeat": s.repeat, "speed": s.speed, "influence": s.influence, "additive": s.additive, "muted": s.muted})).collect::<Vec<_>>())),
            "add_strip" => {
                // ياخذ حركة من المكتبة ويحطها شريط على الخط الزمني (نسخة مستقلة داخل المشروع)
                let lib = self.library("action_library");
                let item = lib.get(u(a, "index")? as usize).ok_or("الحركة غير موجودة بالمكتبة")?.clone();
                let tracks: Vec<Track> = serde_json::from_value(item["tracks"].clone()).map_err(|e| e.to_string())?;
                let id = self.doc.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
                let mut strips = self.doc.strips.clone();
                strips.push(Strip { id, name: item["name"].as_str().unwrap_or("حركة").into(), start: f(a, "start").unwrap_or(0.0),
                    length: item["length"].as_f64().unwrap_or(1.0) as f32, repeat: a.get("repeat").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as u32,
                    speed: 1.0, influence: 1.0, additive: a.get("additive").and_then(|v| v.as_bool()).unwrap_or(false), muted: false, tracks, lane: None, fade_in: None, fade_out: None, layer: false });
                self.exec(Command::SetStrips { strips })?;
                Ok(json!({"id": id}))
            }
            "update_strip" => {
                let id = u(a, "id")?;
                let mut strips = self.doc.strips.clone();
                let s = strips.iter_mut().find(|s| s.id == id).ok_or("الشريط غير موجود")?;
                if let Some(v) = a.get("start").and_then(|v| v.as_f64()) { s.start = v as f32; }
                if let Some(v) = a.get("repeat").and_then(|v| v.as_u64()) { s.repeat = (v as u32).max(1); }
                if let Some(v) = a.get("speed").and_then(|v| v.as_f64()) { s.speed = (v as f32).clamp(0.05, 10.0); }
                if let Some(v) = a.get("influence").and_then(|v| v.as_f64()) { s.influence = (v as f32).clamp(0.0, 1.0); }
                if let Some(v) = a.get("additive").and_then(|v| v.as_bool()) { s.additive = v; }
                if let Some(v) = a.get("muted").and_then(|v| v.as_bool()) { s.muted = v; }
                if let Some(v) = a.get("lane").and_then(|v| v.as_u64()) { s.lane = Some((v as u32).min(63)); }
                if let Some(v) = a.get("fade_in").and_then(|v| v.as_f64()) { s.fade_in = (v > 0.0).then_some(v as f32); }
                if let Some(v) = a.get("fade_out").and_then(|v| v.as_f64()) { s.fade_out = (v > 0.0).then_some(v as f32); }
                self.exec(Command::SetStrips { strips })?;
                Ok(Value::Null)
            }
            "remove_strip" => {
                let id = u(a, "id")?;
                let mut strips = self.doc.strips.clone();
                let n = strips.len(); strips.retain(|s| s.id != id);
                if strips.len() == n { return Err("الشريط غير موجود".into()); }
                self.exec(Command::SetStrips { strips })?;
                Ok(Value::Null)
            }
            "save_action" => {
                // مكتبة الحركات: مفاتيح العظام بين إطارين، بإطار نسبي
                let name = a.get("name").and_then(|v| v.as_str()).unwrap_or("حركة").to_string();
                let (from, to) = (f(a, "from")?, f(a, "to")?);
                if to <= from { return Err("لازم نهاية الحركة بعد بدايتها".into()); }
                let tracks: Vec<Value> = self.doc.tracks.iter().filter(|t| matches!(t.target, Target::Bone(_))).filter_map(|t| {
                    let keys: Vec<Key> = t.keys.iter().filter(|k| k.frame >= from - 1e-4 && k.frame <= to + 1e-4).map(|k| Key { frame: k.frame - from, ..k.clone() }).collect();
                    (!keys.is_empty()).then(|| json!({"target": t.target, "channel": t.channel, "keys": keys}))
                }).collect();
                if tracks.is_empty() { return Err("ماكو مفاتيح عظام بهالمدى".into()); }
                let mut lib = self.library("action_library");
                lib.push(json!({"name": name, "length": to - from, "tracks": tracks}));
                self.set_library("action_library", &lib);
                Ok(json!(lib.len() - 1))
            }
            "library" => {
                let kind = if a.get("kind").and_then(|v| v.as_str()) == Some("action") { "action_library" } else { "pose_library" };
                Ok(json!(self.library(kind).iter().map(|v| json!({"name": v["name"], "length": v.get("length")})).collect::<Vec<_>>()))
            }
            "delete_library_item" => {
                let kind = if a.get("kind").and_then(|v| v.as_str()) == Some("action") { "action_library" } else { "pose_library" };
                let mut lib = self.library(kind); let i = u(a, "index")? as usize;
                if i >= lib.len() { return Err("العنصر غير موجود".into()); }
                lib.remove(i); self.set_library(kind, &lib); Ok(Value::Null)
            }
            "apply_pose" => {
                // يحط مفاتيح الوضعية بالإطار (مزج 0..1 ويا الوضعية الحالية)، أمر واحد ينرجع
                let lib = self.library("pose_library");
                let item = lib.get(u(a, "index")? as usize).ok_or("الوضعية غير موجودة")?.clone();
                let frame = f(a, "frame")?;
                let mix = a.get("blend").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
                let cur = anim::evaluate_keys(&self.doc, frame);
                let mut tracks = self.doc.tracks.clone();
                let mut n = 0;
                for b in item["bones"].as_array().into_iter().flatten() {
                    let v: Vec<f32> = b.as_array().map(|x| x.iter().map(|y| y.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default();
                    if v.len() < 6 { continue; }
                    let id = v[0] as Id;
                    let Some(bi) = self.doc.bone_index(id) else { continue };
                    let l = &cur.locals[bi];
                    for (ch, now, want) in [(Channel::X, l.x, v[1]), (Channel::Y, l.y, v[2]), (Channel::Rot, l.rot, v[3]), (Channel::Sx, l.sx, v[4]), (Channel::Sy, l.sy, v[5])] {
                        put_key(&mut tracks, Target::Bone(id), ch, frame, now + (want - now) * mix);
                    }
                    n += 1;
                }
                if n == 0 { return Err("عظام هالوضعية مو موجودة بهالمشروع".into()); }
                self.exec(Command::ReplaceTracks { tracks })?;
                Ok(json!(n))
            }
            "apply_action" => {
                // يلصق الحركة من الإطار، ويكررها repeat مرة، ويشيل المفاتيح القديمة بمداها
                let lib = self.library("action_library");
                let item = lib.get(u(a, "index")? as usize).ok_or("الحركة غير موجودة")?.clone();
                let at = f(a, "frame")?;
                let rep = a.get("repeat").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 50) as usize;
                let len = item["length"].as_f64().unwrap_or(0.0) as f32;
                let src: Vec<Track> = serde_json::from_value(item["tracks"].clone()).map_err(|e| e.to_string())?;
                let mut tracks = self.doc.tracks.clone();
                let end = at + len * rep as f32;
                let mut n = 0;
                for t in &src {
                    if let Target::Bone(id) = t.target { if self.doc.bone_index(id).is_none() { continue; } }
                    if let Some(dst) = tracks.iter_mut().find(|d| d.target == t.target && d.channel == t.channel) { dst.keys.retain(|k| k.frame < at - 1e-4 || k.frame > end + 1e-4); }
                    for r in 0..rep { for k in &t.keys {
                        put_key_i(&mut tracks, t.target, t.channel, at + len * r as f32 + k.frame, k.value, k.interp); n += 1;
                    } }
                }
                if n == 0 { return Err("عظام هالحركة مو موجودة بهالمشروع".into()); }
                if end > self.doc.frames as f32 { return Err(format!("الحركة تطلع برا المشهد: تحتاج {} إطار", end.ceil())); }
                self.exec(Command::ReplaceTracks { tracks })?;
                Ok(json!(n))
            }
            "cycles" => Ok(json!(self.doc.cycles)),
            "markers" => Ok(Value::Object(self.library_map("markers"))),
            "set_marker" => {
                // علامات الخط الزمني: ملاحظة على إطار (نص فاضي يشيلها)
                let fr = u(a, "frame")?;
                if fr >= self.doc.frames as u64 { return Err("الإطار برا المشهد".into()); }
                let text = a.get("text").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let mut m = self.library_map("markers");
                if text.is_empty() { m.remove(&fr.to_string()); } else { m.insert(fr.to_string(), json!(text)); }
                self.doc.meta.insert("markers".into(), Value::Object(m).to_string());
                self.revision += 1;
                Ok(Value::Null)
            }
            "shift_cells" => {
                // ورقة التعريض (X-Sheet): نطوّل أو نقصّر مدة الرسمة بإزاحة كل الرسمات من إطار معيّن
                let lid = u(a, "layer")?;
                let from = u(a, "from")? as i64;
                let by = a.get("by").and_then(|v| v.as_i64()).ok_or("by مطلوب")?;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                if l.locked { return Err("الطبقة مقفولة".into()); }
                let last = self.doc.frames as i64 - 1;
                if by < 0 {
                    // التقصير ما يمسح رسمة: لازم يكون قبل أول رسمة بعدها فراغ كافي
                    let prev = l.cells.iter().filter(|c| (c.frame as i64) < from).map(|c| c.frame as i64).max();
                    if let Some(p) = prev { if from + by <= p { return Err("ما يصير أقصر من إطار واحد".into()); } }
                    else if from + by < 0 { return Err("ما يصير قبل أول إطار".into()); }
                }
                for c in l.cells.iter_mut() { if c.frame as i64 >= from { let nf = c.frame as i64 + by; if nf > last { return Err("الرسمات تطلع برا المشهد: زيد عدد الإطارات".into()); } c.frame = nf as u32; } }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "retime" => {
                // إعادة توقيت الرسمات (مثل Flare): كل رسمة تثبت `hold` إطارات (1=على الواحد، 2=على الاثنين، 3=على الثلاثة).
                // الرسمات تنحسب بترتيبها، فالحركة نفسها تصير أسرع أو أبطأ بدون ما تنمسح رسمة.
                let lid = u(a, "layer")?;
                let hold = u(a, "hold")?.clamp(1, 12) as u32;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                if l.locked { return Err("الطبقة مقفولة".into()); }
                l.cells.sort_by_key(|c| c.frame);
                let first = l.cells.first().map_or(0, |c| c.frame);
                let need = first + l.cells.len() as u32 * hold;
                if need > self.doc.frames { return Err(format!("تحتاج {need} إطار: زيد عدد إطارات المشهد").into()); }
                for (i, c) in l.cells.iter_mut().enumerate() { c.frame = first + i as u32 * hold; }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(json!({"frames": need}))
            }
            "ping_pong" => {
                // ذهاب وإياب: نضيف نسخ الرسمات بالعكس بعد آخر رسمة، بنفس التوقيت، حتى الحركة ترجع لأولها
                let lid = u(a, "layer")?;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                if l.locked { return Err("الطبقة مقفولة".into()); }
                l.cells.sort_by_key(|c| c.frame);
                let n = l.cells.len();
                if n < 2 { return Err("تحتاج رسمتين على الأقل".into()); }
                let step = (l.cells[1].frame - l.cells[0].frame).max(1);
                let last = l.cells[n - 1].frame;
                let mut next = last + step;
                let mut extra = vec![];
                for i in (1..n - 1).rev() {
                    let mut c = l.cells[i].clone();
                    for s in c.strokes.iter_mut() { s.id = 0; }
                    c.frame = next; next += step;
                    extra.push(c);
                }
                if next > self.doc.frames { return Err(format!("تحتاج {next} إطار: زيد عدد إطارات المشهد").into()); }
                // أرقام جديدة للخطوط المنسوخة
                for c in extra.iter_mut() { for s in c.strokes.iter_mut() { s.id = self.doc.alloc(); } }
                l.cells.extend(extra);
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(json!({"frames": next}))
            }
            "ensure_pivot" => {
                // نقطة دوران الطبقة = مركز رسمتها (إذا ما عندها)، حتى اللف والتكبير يصير حول نصها
                let lid = u(a, "layer")?;
                let l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?;
                if l.pivot.is_some() { return Ok(Value::Null); }
                let src = render::cell_source(&self.doc, l).id;
                let fr = f(a, "frame").unwrap_or(0.0);
                let Some(b) = render::strokes_bbox(&self.doc, fr, src, &[]).or_else(|| (0..self.doc.frames).find_map(|x| render::strokes_bbox(&self.doc, x as f32, src, &[]))) else { return Ok(Value::Null) };
                let mut nl = l.clone(); nl.pivot = Some([(b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0]);
                self.exec(Command::ReplaceLayer { layer: nl })?;
                Ok(Value::Null)
            }
            "layer_motion" => {
                // حركة الطبقة كلها بإطار: [إزاحة س، إزاحة ص، دوران بالدرجات، حجم]
                let lid = u(a, "layer")?;
                let li = self.doc.layer_index(lid).ok_or("الطبقة غير موجودة")?;
                let m = anim::evaluate(&self.doc, f(a, "frame").unwrap_or(0.0)).layer_move[li];
                Ok(json!([m[0], m[1], m[2].to_degrees(), m[3]]))
            }
            "bake_expression" => {
                // معادلة → مفاتيح لكل إطار (تنرجع بتراجع واحد). القيمة تنضاف فوق القيمة الحالية إذا add=true.
                let src = a.get("expr").and_then(|v| v.as_str()).ok_or("اكتب المعادلة")?.to_string();
                let channel: Channel = serde_json::from_value(a.get("channel").cloned().ok_or("channel مطلوب")?).map_err(|e| format!("قناة غير صالحة: {e}"))?;
                let target: Target = serde_json::from_value(a.get("target").cloned().ok_or("target مطلوب")?).map_err(|e| format!("هدف غير صالح: {e}"))?;
                let from = a.get("from").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                let to = a.get("to").and_then(|v| v.as_u64()).map(|v| v as u32).unwrap_or(self.doc.frames - 1).min(self.doc.frames - 1);
                if to < from { return Err("المدى غلط".into()); }
                let deg = channel == Channel::Rot;
                let fps = self.doc.fps as f32;
                let seed = (src.len() as u32).wrapping_mul(2654435761) ^ from;
                let mut cmds = vec![];
                for fr in from..=to {
                    let cx = expr::Ctx { t: fr as f32 / fps, f: fr as f32, fps, seed };
                    let v = expr::eval(&src, &cx).map_err(|e| format!("بالإطار {}: {e}", fr + 1))?;
                    let v = if deg { v.to_radians() } else { v };
                    cmds.push(Command::SetKey { target, channel, frame: fr as f32, value: v, interp: Interp::Linear });
                }
                if let Target::Layer(id) = target {
                    if matches!(channel, Channel::Rot | Channel::Sx) && self.doc.layer(id).map_or(false, |l| l.pivot.is_none()) {
                        self.call("ensure_pivot", &json!({"layer": id, "frame": from}))?;
                    }
                }
                let n = cmds.len();
                self.exec(Command::Batch { cmds })?;
                Ok(json!(n))
            }
            "timelapse_steps" => {
                // أرقام الخطوط الظاهرة بهالإطار بترتيب رسمها (الرقم الأصغر انرسم أول)
                let fr = f(a, "frame")? as u32;
                let mut ids: Vec<Id> = vec![];
                for l in &self.doc.layers { if let Some(ci) = Document::cell_index_at(l, fr) { ids.extend(l.cells[ci].strokes.iter().map(|s| s.id)); } }
                ids.sort();
                Ok(json!(ids))
            }
            "set_reveal" => { self.reveal = a.get("max").and_then(|v| v.as_u64()); Ok(Value::Null) }
            "set_parents" => {
                // أكثر من أب بأوزان: [[عظمة، وزن]...]؛ قائمة فاضية تلغيه
                let id = u(a, "layer")?;
                let mut l = self.doc.layer(id).ok_or("الطبقة مو موجودة")?.clone();
                let list: Vec<(Id, f32)> = serde_json::from_value(a.get("parents").cloned().unwrap_or(json!([]))).map_err(|e| format!("قائمة الآباء غلط: {e}"))?;
                for (b, w) in &list { if self.doc.bone(*b).is_none() { return Err("عظمة مو موجودة".into()); } if !(w.is_finite() && *w >= 0.0) { return Err("الوزن لازم رقم موجب".into()); } }
                if !list.is_empty() && l.kind != LayerKind::Draw { return Err("أكثر من أب يشتغل لطبقات الرسم".into()); }
                l.parents = list.into_iter().filter(|p| p.1 > 0.0).collect();
                if !l.parents.is_empty() { l.bone = None; }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "set_z3d" => {
                let id = u(a, "layer")?;
                let mut l = self.doc.layer(id).ok_or("الطبقة مو موجودة")?.clone();
                l.z3d = f(a, "z")?.clamp(-5000.0, 50000.0);
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "merge_down" => {
                // دمج الطبقة ويا الي تحتها (مثل ibisPaint): لكل بداية رسمة بأي طبقتين، الرسمة الجديدة = الي تحت + الي فوق
                let id = u(a, "layer")?;
                let i = self.doc.layers.iter().position(|l| l.id == id).ok_or("الطبقة مو موجودة")?;
                if i == 0 { return Err("ماكو طبقة تحتها".into()); }
                let (top, below) = (self.doc.layers[i].clone(), self.doc.layers[i - 1].clone());
                if top.kind != LayerKind::Draw || below.kind != LayerKind::Draw { return Err("الدمج يشتغل على طبقات الرسم بس (مو الصور)".into()); }
                if top.symbol_of.is_some() || below.symbol_of.is_some() { return Err("فكّ نسخة الرمز أول".into()); }
                if top.bone != below.bone || top.clip.is_some() != below.clip.is_some() { return Err("الطبقتين مربوطات بشكل مختلف (عظمة أو قص)، ما ينفع ندمجهن بدون ما يتغير الشكل".into()); }
                let moved = |l: &Layer| self.doc.tracks.iter().any(|t| t.target == Target::Layer(l.id) && !t.keys.is_empty());
                if moved(&top) || moved(&below) { return Err("وحدة من الطبقتين بيها حركة طبقة؛ الدمج يغيّر الحركة، فما سويناه".into()); }
                let mut starts: Vec<u32> = top.cells.iter().chain(below.cells.iter()).map(|c| c.frame).collect();
                starts.sort(); starts.dedup();
                let k = if below.opacity > 0.0 { top.opacity / below.opacity } else { 1.0 };
                let mut merged = below.clone();
                merged.cells = vec![];
                for f in starts {
                    let mut strokes = vec![];
                    if let Some(ci) = Document::cell_index_at(&below, f) { for s in &below.cells[ci].strokes { strokes.push(Stroke { id: self.doc.alloc(), ..s.clone() }); } }
                    if let Some(ci) = Document::cell_index_at(&top, f) { for s in &top.cells[ci].strokes { strokes.push(Stroke { id: self.doc.alloc(), opacity: (s.opacity * k).clamp(0.0, 1.0), ..s.clone() }); } }
                    merged.cells.push(Cell { frame: f, strokes });
                }
                self.exec(Command::Batch { cmds: vec![Command::ReplaceLayer { layer: merged }, Command::RemoveLayer { id }] })?;
                Ok(json!(below.id))
            }
            "clear_layer" => {
                // تفريغ رسمة الإطار الحالي (أو كل الرسمات) بدون ما تنحذف الطبقة
                let id = u(a, "layer")?;
                let all = a.get("all").and_then(|v| v.as_bool()).unwrap_or(false);
                let l = self.doc.layer(id).ok_or("الطبقة مو موجودة")?;
                let ids: Vec<Id> = if all { l.cells.iter().flat_map(|c| c.strokes.iter().map(|s| s.id)).collect() } else {
                    let fr = f(a, "frame")? as u32;
                    Document::cell_index_at(l, fr).map(|ci| l.cells[ci].strokes.iter().map(|s| s.id).collect()).unwrap_or_default()
                };
                if ids.is_empty() { return Ok(json!(0)); }
                let n = ids.len();
                self.exec(Command::RemoveStrokes { layer: id, ids })?;
                Ok(json!(n))
            }
            "duplicate_symbol" => {
                // المكرّر (Mograph Duplicator): نسخ رمز بشبكة أو دائرة أو خط
                let lid = u(a, "layer")?;
                let kind = a.get("kind").and_then(|v| v.as_str()).unwrap_or("grid").to_string();
                let count = a.get("count").and_then(|v| v.as_u64()).unwrap_or(6).clamp(1, 200) as usize;
                let gap = a.get("spacing").and_then(|v| v.as_f64()).unwrap_or(80.0) as f32;
                let fr = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0);
                let cols = ((count as f32).sqrt().ceil() as usize).max(1);
                self.history.begin();
                let mut ids = vec![];
                for i in 0..count {
                    let (dx, dy, rot) = match kind.as_str() {
                        "circle" => { let t = (i + 1) as f32 / (count + 1) as f32 * std::f32::consts::TAU; (gap * t.cos() - gap, gap * t.sin(), t.to_degrees()) }
                        "line" => (gap * (i + 1) as f32, 0.0, 0.0),
                        _ => { let k = i + 1; (gap * (k % cols) as f32, gap * (k / cols) as f32, 0.0) }
                    };
                    let r = match self.call("symbol_instance", &json!({"layer": lid, "dx": dx, "dy": dy, "frame": fr})) { Ok(r) => r, Err(e) => { self.history.rollback(&mut self.doc); self.revision += 1; return Err(e); } };
                    let id = r["id"].as_u64().unwrap_or(0);
                    if rot != 0.0 { let _ = self.exec(Command::SetKey { target: Target::Layer(id), channel: Channel::Rot, frame: fr as f32, value: rot.to_radians(), interp: Interp::Linear }); }
                    ids.push(id);
                }
                self.history.commit();
                Ok(json!({"ids": ids}))
            }
            "symbol_instance" => {
                // رمز: نسخة حيّة من رسمة طبقة، تنحط فوقها بإزاحة صغيرة وتتحرك لوحدها
                let src_id = u(a, "layer")?;
                let src = self.doc.layer(src_id).ok_or("الطبقة غير موجودة")?;
                let src = render::cell_source(&self.doc, src);
                if src.kind != LayerKind::Draw { return Err("الرموز لطبقات الرسم بس".into()); }
                let root = src.id;
                let (src_name, src_bone) = (src.name.clone(), src.bone);
                let n = self.doc.layers.iter().filter(|l| l.symbol_of == Some(root)).count() + 1;
                let b = (0..self.doc.frames).find_map(|fr| render::strokes_bbox(&self.doc, fr as f32, root, &[])).ok_or("الطبقة فاضية: ارسم شي أول")?;
                let idx = self.doc.layer_index(root).unwrap() + n;
                let mut l = Layer::new_draw(self.doc.alloc(), &format!("{src_name} — نسخة {n}"));
                l.cells = vec![];
                l.symbol_of = Some(root);
                l.pivot = Some([(b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0]);
                l.bone = src_bone;
                let id = l.id;
                let dx = a.get("dx").and_then(|v| v.as_f64()).unwrap_or(((b.2 - b.0) * 0.6 + 20.0) as f64 * n as f64) as f32;
                let dy = a.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let fr = a.get("frame").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
                let cmds = vec![
                    Command::InsertLayer { index: idx.min(self.doc.layers.len()), layer: l },
                    Command::SetKey { target: Target::Layer(id), channel: Channel::X, frame: fr, value: dx, interp: Interp::Linear },
                    Command::SetKey { target: Target::Layer(id), channel: Channel::Y, frame: fr, value: dy, interp: Interp::Linear },
                ];
                self.exec(Command::Batch { cmds })?;
                Ok(json!({"id": id}))
            }
            "symbol_unlink" => {
                // تفك النسخة عن الأصل: تصير رسمة مستقلة تكدر تعدلها
                let lid = u(a, "layer")?;
                let l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?;
                let src = l.symbol_of.and_then(|s| self.doc.layer(s)).ok_or("هذي مو نسخة رمز")?;
                let mut nl = l.clone();
                nl.cells = src.cells.clone();
                for c in nl.cells.iter_mut() { for s in c.strokes.iter_mut() { s.id = 0; } }
                nl.symbol_of = None;
                for c in nl.cells.iter_mut() { for s in c.strokes.iter_mut() { s.id = self.doc.alloc(); } }
                self.exec(Command::ReplaceLayer { layer: nl })?;
                Ok(Value::Null)
            }
            "follow_path" => {
                // مسار الحركة المرسوم (مثل Flare/فلاش): ترسم خط بطبقة، والطبقة الثانية تمشي عليه من إطار لإطار.
                // مركز الرسمة يلصق ببداية الخط ويمشي بسرعة ثابتة على طوله؛ مع orient تلف ويا اتجاه الخط.
                let lid = u(a, "layer")?;
                // "character": الشخصية كلها (كل طبقاتها المربوطة بعظام) تمشي، وقدميها على الخط
                let whole = a.get("character").and_then(|v| v.as_bool()).unwrap_or(false);
                let pl = u(a, "path_layer")?;
                let from = u(a, "from")? as u32;
                let to = u(a, "to")? as u32;
                if to <= from { return Err("إطار النهاية لازم بعد البداية".into()); }
                if to >= self.doc.frames { return Err("إطار النهاية برا المشهد".into()); }
                if !whole && lid == pl { return Err("اختار طبقة ثانية للمسار".into()); }
                let orient = a.get("orient").and_then(|v| v.as_bool()).unwrap_or(false);
                let path_l = self.doc.layer(pl).ok_or("طبقة المسار غير موجودة")?;
                let ci = Document::cell_index_at(path_l, from).ok_or("ارسم خط المسار بطبقة المسار")?;
                let st = match a.get("stroke").and_then(|v| v.as_u64()) {
                    Some(id) => path_l.cells[ci].strokes.iter().find(|s| s.id == id),
                    None => path_l.cells[ci].strokes.last(),
                }.ok_or("ما لكيت خط المسار")?;
                let pts: Vec<(f32, f32)> = st.points.iter().map(|p| (p.x, p.y)).collect();
                if pts.len() < 2 { return Err("خط المسار قصير".into()); }
                // أطوال تراكمية
                let mut acc = vec![0.0f32];
                for w in pts.windows(2) { let d = ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt(); acc.push(acc.last().unwrap() + d); }
                let total = *acc.last().unwrap();
                if total < 1.0 { return Err("خط المسار قصير".into()); }
                let at = |d: f32| -> ((f32, f32), f32) {
                    let i = acc.partition_point(|&v| v < d).clamp(1, pts.len() - 1);
                    let (a0, b0) = (pts[i - 1], pts[i]);
                    let seg = (acc[i] - acc[i - 1]).max(1e-6);
                    let k = ((d - acc[i - 1]) / seg).clamp(0.0, 1.0);
                    ((a0.0 + (b0.0 - a0.0) * k, a0.1 + (b0.1 - a0.1) * k), (b0.1 - a0.1).atan2(b0.0 - a0.0))
                };
                let mut cmds = vec![];
                let mut ids = vec![lid];
                if whole {
                    let bound: Vec<Id> = self.doc.layers.iter().filter(|l| l.id != pl && !l.locked && !intel::layer_influence(l).0.is_empty()).map(|l| l.id).collect();
                    if !bound.is_empty() { ids = bound; }
                    ids.retain(|i| *i != pl);
                }
                let layer = self.doc.layer(ids[0]).ok_or("الطبقة غير موجودة")?;
                if layer.locked { return Err("الطبقة مقفولة".into()); }
                // نقطة الطبقة: مركز رسمتها (إذا ما عندها نقطة). الشخصية كلها: منتصف قدميها
                let pivot = if whole {
                    let b = ids.iter().filter(|i| self.doc.layer(**i).is_some_and(|l| l.visible)).filter_map(|i| render::strokes_bbox(&self.doc, from as f32, *i, &[])).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))).ok_or("الطبقة فاضية")?;
                    [(b.0 + b.2) / 2.0, b.3]
                } else { match layer.pivot {
                    Some(p) => p,
                    None => {
                        let b = render::strokes_bbox(&self.doc, from as f32, lid, &[]).ok_or("الطبقة فاضية")?;
                        let p = [(b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0];
                        let mut l = layer.clone(); l.pivot = Some(p);
                        cmds.push(Command::ReplaceLayer { layer: l });
                        p
                    }
                } };
                let a0 = at(0.0).1;
                for fr in from..=to {
                    let t = (fr - from) as f32 / (to - from) as f32;
                    let ((x, y), ang) = at(t * total);
                    for lid in &ids {
                    let tg = Target::Layer(*lid);
                    cmds.push(Command::SetKey { target: tg, channel: Channel::X, frame: fr as f32, value: x - pivot[0], interp: Interp::Linear });
                    cmds.push(Command::SetKey { target: tg, channel: Channel::Y, frame: fr as f32, value: y - pivot[1], interp: Interp::Linear });
                    if orient && !whole { cmds.push(Command::SetKey { target: tg, channel: Channel::Rot, frame: fr as f32, value: geom::wrap_angle(ang - a0), interp: Interp::Linear }); }
                    }
                }
                let n = to - from + 1;
                self.exec(Command::Batch { cmds })?;
                Ok(json!({"keys": n, "length": total}))
            }
            "hooks" => {
                // خطافات طبقة بإطار: [{id, name, x, y, keyed}] + الطبقة مربوطة بيا خطاف
                let l = self.doc.layer(u(&a, "layer")?).ok_or("الطبقة غير موجودة")?;
                let fr = f(&a, "frame").unwrap_or(0.0);
                let list: Vec<Value> = l.hooks.iter().filter_map(|h| h.at(fr).map(|(x, y)| json!({"id": h.id, "name": h.name, "x": x, "y": y,
                    "keyed": h.keys.iter().any(|k| (k[0] - fr.round()).abs() < 1e-4)}))).collect();
                Ok(json!({"hooks": list, "hook_to": l.hook_to}))
            }
            "hook_add" | "hook_set" => {
                // hook_add: خطاف جديد بمفتاح بهالإطار. hook_set: يحط/يحرك مفتاح الخطاف بهالإطار.
                let lid = u(&a, "layer")?;
                let (fr, x, y) = (f(&a, "frame")?, f(&a, "x")?, f(&a, "y")?);
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                let id = if method == "hook_add" {
                    let id = self.doc.alloc();
                    let name = a.get("name").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("خطاف {}", l.hooks.len() + 1));
                    let mut h = model::Hook { id, name, keys: vec![] }; h.set(fr, x, y); l.hooks.push(h); id
                } else {
                    let hid = u(&a, "hook")?;
                    l.hooks.iter_mut().find(|h| h.id == hid).ok_or("الخطاف غير موجود")?.set(fr, x, y); hid
                };
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(json!({"id": id}))
            }
            "hook_remove" => {
                let lid = u(&a, "layer")?; let hid = u(&a, "hook")?;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                if let Some(fr) = f(&a, "frame").ok() {
                    // يشيل مفتاح هالإطار بس (يبقى خطاف بمفتاح واحد على الأقل)
                    let h = l.hooks.iter_mut().find(|h| h.id == hid).ok_or("الخطاف غير موجود")?;
                    if h.keys.len() <= 1 { return Err("هذا آخر مفتاح؛ شيل الخطاف كله".into()); }
                    h.keys.retain(|k| (k[0] - fr.round()).abs() > 1e-4);
                } else {
                    l.hooks.retain(|h| h.id != hid);
                }
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "hook_attach" => {
                // يربط طبقة بخطاف طبقة ثانية: {layer, to_layer, hook, frame}. to_layer = null يفك الربط.
                let lid = u(&a, "layer")?;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                l.hook_to = match a.get("to_layer").and_then(|v| v.as_u64()) {
                    None => None,
                    Some(to) => {
                        if to == lid { return Err("ما تنربط الطبقة بنفسها".into()); }
                        let hid = u(&a, "hook")?;
                        let pl = self.doc.layer(to).ok_or("طبقة الخطاف غير موجودة")?;
                        if !pl.hooks.iter().any(|h| h.id == hid) { return Err("الخطاف غير موجود".into()); }
                        // منع الحلقة: الطبقة الأب ما لازم تكون مربوطة (بسلسلة) بهالطبقة
                        let mut cur = pl.hook_to; let mut n = 0;
                        while let Some(h) = cur { if h.layer == lid || n > 16 { return Err("هذا الربط يسوي حلقة".into()); } cur = self.doc.layer(h.layer).and_then(|x| x.hook_to); n += 1; }
                        Some(model::HookLink { layer: to, hook: hid, ref_frame: f(&a, "frame").unwrap_or(0.0).round() })
                    }
                };
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "set_effects" => {
                // مؤثرات الطبقة: {layer, effects: [{kind: shadow|glow|blur|adjust, ...}]}
                let lid = u(a, "layer")?;
                let effects: Vec<LayerFx> = serde_json::from_value(a.get("effects").cloned().unwrap_or(json!([]))).map_err(|e| format!("مؤثر غير صحيح: {e}"))?;
                let mut l = self.doc.layer(lid).ok_or("الطبقة غير موجودة")?.clone();
                l.effects_off = a.get("off").and_then(|v| v.as_array()).map(|v| v.iter().map(|b| b.as_bool().unwrap_or(false)).collect()).unwrap_or_default();
                l.effects_off.resize(effects.len(), false);
                if l.effects_off.iter().all(|b| !b) { l.effects_off.clear(); }
                l.effects = effects;
                self.exec(Command::ReplaceLayer { layer: l })?;
                Ok(Value::Null)
            }
            "set_interp_at" => {
                // يغيّر نوع التنعيم لكل مفتاح بهذا الإطار (أو لعظمة وحدة): الحركة من هذا المفتاح للي بعده
                let fr = f(a, "frame")?.round();
                let only = a.get("bone").and_then(|v| v.as_u64());
                let interp: Interp = serde_json::from_value(a.get("interp").cloned().ok_or("interp مطلوب")?).map_err(|e| format!("تنعيم غير صالح: {e}"))?;
                let mut tracks = self.doc.tracks.clone();
                let mut n = 0;
                for t in tracks.iter_mut() {
                    if let Some(b) = only { if t.target != Target::Bone(b) { continue; } }
                    for k in t.keys.iter_mut() { if (k.frame - fr).abs() < 1e-4 { k.interp = interp; n += 1; } }
                }
                if n > 0 { self.exec(Command::ReplaceTracks { tracks })?; }
                Ok(json!(n))
            }
            // «إضافة إطار إذا مو موجود»: خلية رسم بهالإطار للطبقة؛ إذا موجودة ما يصير شي
            "add_frame_if_missing" => {
                let layer = u(a, "layer")?;
                let frame = f(a, "frame")?.max(0.0).round() as u32;
                let l = self.doc.layers.iter().find(|l| l.id == layer).ok_or("الطبقة غير موجودة")?;
                if l.cells.iter().any(|c| c.frame == frame) { return Ok(json!({"added": false})); }
                let copy = a.get("copy").and_then(|v| v.as_bool()).unwrap_or(false);
                self.exec(Command::AddCell { layer, frame, copy })?;
                Ok(json!({"added": true}))
            }
            // «حذف كل الإطارات»: الخط الزمني يرجع إطار واحد بس؛ كل مفاتيح الحركة والتبديل والشرائح تنحذف،
            // وكل طبقة تبقى برسمتها الأولى. خطوة وحدة، والتراجع يرجع كلشي (حتى لو 1000 إطار وأكثر).
            "clear_all_frames" => {
                let mut d = self.doc.clone();
                let keys: usize = d.tracks.iter().map(|t| t.keys.len()).sum::<usize>() + d.switches.iter().map(|s| s.keys.len()).sum::<usize>();
                let frames = d.frames;
                d.tracks.clear();
                for s in d.switches.iter_mut() { s.keys.clear(); }
                d.strips.clear();
                let mut cells = 0;
                for l in d.layers.iter_mut() {
                    l.cells.sort_by_key(|c| c.frame);
                    if l.cells.len() > 1 { cells += l.cells.len() - 1; l.cells.truncate(1); }
                    if let Some(c) = l.cells.first_mut() { c.frame = 0; }
                }
                d.frames = 1;
                self.exec(Command::Snapshot { doc: Box::new(d) })?;
                Ok(json!({"keys": keys, "cells": cells, "frames": frames}))
            }
            // زر +: إطار جديد بعد الإطار الحالي؛ كل شي بعده يتأخر إطار (الحركة ما تنقص)
            "insert_frame" => {
                let at = f(a, "frame")?.max(0.0).round();
                let n = a.get("count").and_then(|v| v.as_u64()).unwrap_or(1).clamp(1, 10000) as u32;
                let mut d = self.doc.clone();
                let nf = n as f32;
                for t in d.tracks.iter_mut() { for k in t.keys.iter_mut() { if k.frame > at + 1e-3 { k.frame += nf; } } }
                for l in d.layers.iter_mut() { for c in l.cells.iter_mut() { if c.frame as f32 > at { c.frame += n; } } }
                for s in d.switches.iter_mut() { for k in s.keys.iter_mut() { if k[0] as f32 > at { k[0] += n; } } }
                for st in d.strips.iter_mut() { if st.start > at { st.start += nf; } }
                d.frames += n;
                self.exec(Command::Snapshot { doc: Box::new(d) })?;
                Ok(json!({"frames": self.doc.frames}))
            }
            // زر −: يحذف الإطار الي واقف عليه؛ مفاتيحه تنحذف والي بعده يتقدم إطار
            "delete_frame" => {
                let at = f(a, "frame")?.max(0.0).round();
                if self.doc.frames <= 1 { return Err("هذا آخر إطار؛ المشهد لازم بيه إطار واحد على الأقل".into()); }
                let mut d = self.doc.clone();
                for t in d.tracks.iter_mut() {
                    t.keys.retain(|k| (k.frame - at).abs() > 1e-3);
                    for k in t.keys.iter_mut() { if k.frame > at { k.frame -= 1.0; } }
                }
                d.tracks.retain(|t| !t.keys.is_empty());
                let ai = at as u32;
                for l in d.layers.iter_mut() {
                    l.cells.sort_by_key(|c| c.frame);
                    // رسمة تبدي بهالإطار تنحذف، إلا إذا هي الوحيدة بالطبقة
                    if l.cells.len() > 1 { l.cells.retain(|c| c.frame != ai); }
                    for c in l.cells.iter_mut() { if c.frame > ai { c.frame -= 1; } }
                    l.cells.dedup_by_key(|c| c.frame);
                }
                for s in d.switches.iter_mut() {
                    s.keys.retain(|k| k[0] != ai);
                    for k in s.keys.iter_mut() { if k[0] > ai { k[0] -= 1; } }
                }
                for st in d.strips.iter_mut() { if st.start > at { st.start -= 1.0; } }
                d.frames -= 1;
                self.exec(Command::Snapshot { doc: Box::new(d) })?;
                Ok(json!({"frames": self.doc.frames}))
            }
            "clear_keys_at" => {
                let fr = f(a, "frame")?.round();
                let only = a.get("bone").and_then(|v| v.as_u64());
                let mut cmds = vec![];
                for t in &self.doc.tracks {
                    if let Some(b) = only { if t.target != Target::Bone(b) { continue; } }
                    if t.keys.iter().any(|k| (k.frame - fr).abs() < 1e-4) {
                        cmds.push(Command::RemoveKey { target: t.target, channel: t.channel, frame: fr });
                    }
                }
                let n = cmds.len();
                if n > 0 { self.exec(Command::Batch { cmds })?; }
                Ok(json!(n))
            }
            "bone_world" => {
                let ctx = render::frame_ctx(&self.doc, f(a, "frame")?);
                let i = self.doc.bone_index(u(a, "bone")?).ok_or("العظمة غير موجودة")?;
                Ok(json!(render::shown_world(&self.doc, &ctx)[i].to_array()))
            }
            "set_meta" => {
                let k = a.get("key").and_then(|v| v.as_str()).ok_or("key")?;
                let v = a.get("value").and_then(|v| v.as_str()).unwrap_or("");
                self.doc.meta.insert(k.into(), v.into());
                self.revision += 1;
                Ok(Value::Null)
            }
            "validate" => {
                self.doc.validate()?;
                Ok(json!(true))
            }
            _ => match self.rig_call(method, a).or_else(|| self.production_call(method, a)) {
                Some(r) => r,
                None => self.plus_call(method, a).or_else(|| self.more_call(method, a)).or_else(|| self.pro_call(method, a)).unwrap_or_else(|| Err(format!("دالة غير معروفة: {method}"))),
            },
        }
    }

    fn erase(&mut self, layer: Id, frame: f32, x: f32, y: f32, r: f32, only: Option<Vec<Id>>) -> Result<Value, String> {
        let fi = frame.max(0.0) as u32;
        let ctx = render::frame_ctx(&self.doc, frame);
        let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
        if l.locked {
            return Err("الطبقة مقفلة".into());
        }
        let Some(ci) = Document::cell_index_at(l, fi) else { return Ok(json!(0)) };
        let cell_frame = l.cells[ci].frame;
        let mut remove = vec![];
        let mut add = vec![];
        for s in l.cells[ci].strokes.iter().filter(|s| only.as_ref().map_or(true, |o| o.contains(&s.id))) {
            // نختبر على الإحداثيات المعروضة
            let posed = render::posed_points(&self.doc, &ctx, l, s);
            let probe = Stroke { points: posed.iter().map(|(x, y, p)| Pt { x: *x, y: *y, p: *p }).collect(), ..s.clone() };
            if s.fill.is_some() && geom::point_in_polygon(x, y, &posed.iter().map(|(a, b, _)| (*a, *b)).collect::<Vec<_>>()) {
                remove.push(s.id);
                continue;
            }
            if let Some(runs) = stroke::erase_split(&probe, x, y, r + s.width * 0.5) {
                remove.push(s.id);
                for run in runs {
                    let pts: Vec<Pt> = run.iter().map(|&i| s.points[i]).collect();
                    let skin = s.skin.as_ref().map(|w| run.iter().map(|&i| w[i]).collect());
                    add.push(Stroke { id: 0, points: pts, skin, fill: None, closed: false, ..s.clone() });
                }
            }
        }
        if remove.is_empty() {
            return Ok(json!(0));
        }
        let n = remove.len();
        let mut cmds = vec![Command::RemoveStrokes { layer, ids: remove }];
        if !add.is_empty() {
            cmds.push(Command::AddStrokes { layer, frame: cell_frame, strokes: add });
        }
        self.exec(Command::Batch { cmds })?;
        Ok(json!(n))
    }

    /// الخلية المعروضة بالإطار لطبقة رسم قابلة للتعديل.
    fn edit_cell(&self, layer: Id, frame: f32) -> Result<(u32, Vec<Stroke>), String> {
        let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
        if l.locked { return Err("الطبقة مقفلة".into()); }
        if l.kind != LayerKind::Draw { return Err("هاي طبقة صورة، اختار طبقة رسم".into()); }
        let Some(ci) = Document::cell_index_at(l, frame.max(0.0) as u32) else { return Ok((0, vec![])) };
        Ok((l.cells[ci].frame, l.cells[ci].strokes.clone()))
    }

    /// يحوّل طبقة صورة لشبكة تشويه cols×rows، كل نقطة تاخذ أوزان من أقرب العظام (bones اختياري).
    fn mesh_bind(&mut self, a: &Value) -> Result<Value, String> {
        let id = u(a, "layer")?;
        let n = |k: &str| a.get(k).and_then(|v| v.as_u64()).unwrap_or(8).clamp(1, 40) as u32;
        let bones: Option<Vec<Id>> = a.get("bones").and_then(|v| v.as_array()).map(|b| b.iter().filter_map(|x| x.as_u64()).map(|x| x as Id).collect());
        let l = self.mesh_grid(id, n("cols"), n("rows"), bones.as_deref())?;
        let n = l.image.as_ref().and_then(|i| i.mesh.as_ref()).map_or(0, |m| m.rest.len());
        self.exec(Command::ReplaceLayer { layer: l })?;
        Ok(json!({ "points": n }))
    }

    /// طبقة الصورة ويا شبكتها (بدون حفظ).
    pub(crate) fn mesh_grid(&self, id: Id, cols: u32, rows: u32, bones: Option<&[Id]>) -> Result<Layer, String> {
        if self.doc.bones.is_empty() { return Err("أضف عظام أول، بعدين حوّل الصورة لشبكة".into()); }
        let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
        let img = l.image.clone().ok_or("هاي مو طبقة صورة")?;
        let ctx = render::frame_ctx(&self.doc, -1.0);
        let r = img.regions.get(img.region as usize).copied().ok_or("الصورة بلا منطقة")?;
        let m = render::image_matrix(&self.doc, &ctx, &l, &img, r);
        let mut rest = vec![];
        for j in 0..=rows { for i in 0..=cols {
            let (x, y) = m.apply(r[2] * i as f32 / cols as f32, r[3] * j as f32 / rows as f32);
            rest.push([x, y]);
        } }
        let restw = rig::world(&self.doc, &rig::rest_locals(&self.doc));
        let idx: Vec<usize> = match bones {
            Some(b) => b.iter().filter_map(|x| self.doc.bone_index(*x)).collect(),
            None => (0..self.doc.bones.len()).collect(),
        };
        let pts: Vec<Pt> = rest.iter().map(|p| Pt { x: p[0], y: p[1], p: 1.0 }).collect();
        let skin = weights::envelope(&self.doc, &restw, &pts, &idx);
        let n = rest.len();
        l.image.as_mut().unwrap().mesh = Some(ImageMesh { cols, rows, rest, skin, rigid: vec![0.0; n], us: vec![], vs: vec![] });
        Ok(l)
    }

    /// فرشاة الصلابة على الشبكة (إحداثيات وضع الراحة): amount موجب يصلّب، سالب يليّن.
    fn mesh_rigid(&mut self, a: &Value) -> Result<Value, String> {
        let id = u(a, "layer")?;
        let (x, y, r) = (f(a, "x")?, f(a, "y")?, f(a, "r")?.max(1.0));
        let k = a.get("amount").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
        let mut l = self.doc.layer(id).ok_or("الطبقة غير موجودة")?.clone();
        let mesh = l.image.as_mut().and_then(|i| i.mesh.as_mut()).ok_or("الطبقة ما بيها شبكة؛ حوّلها لشبكة أول")?;
        let mut n = 0;
        for (p, v) in mesh.rest.iter().zip(mesh.rigid.iter_mut()) {
            let d = ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt();
            if d < r { *v = (*v + k * (1.0 - d / r)).clamp(0.0, 1.0); n += 1; }
        }
        self.exec(Command::ReplaceLayer { layer: l })?;
        Ok(json!(n))
    }

    /// تدرّج لتعبئة الأشكال: ids (فارغة = كل الأشكال المعبّاة بالخلية)، gradient = null يشيله.
    fn set_gradient(&mut self, a: &Value) -> Result<Value, String> {
        let layer = u(a, "layer")?;
        let (_, strokes) = self.edit_cell(layer, f(a, "frame")?)?;
        let ids: Vec<u64> = a.get("ids").and_then(|v| v.as_array()).map(|v| v.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
        let g: Option<model::Gradient> = match a.get("gradient") { None | Some(Value::Null) => None, Some(v) => Some(serde_json::from_value(v.clone()).map_err(|e| e.to_string())?) };
        let changed: Vec<Stroke> = strokes.into_iter()
            .filter(|s| s.fill.is_some() && (ids.is_empty() || ids.contains(&(s.id as u64))))
            .map(|s| Stroke { gradient: g, ..s }).collect();
        let n = changed.len();
        if n == 0 { return Err("ماكو شكل معبّى بهالخلية (التدرّج يحتاج شكل مسكّر بتعبئة)".into()); }
        self.exec(Command::SetStrokes { layer, strokes: changed })?;
        Ok(json!(n))
    }

    /// أدوات الخطوط بالفرشاة: smooth (كيّ)، magnet (مغناطيس، dx/dy)، thicken، thin.
    fn sculpt(&mut self, a: &Value) -> Result<Value, String> {
        let layer = u(a, "layer")?;
        let (_, strokes) = self.edit_cell(layer, f(a, "frame")?)?;
        let (x, y, r) = (f(a, "x")?, f(a, "y")?, f(a, "r")?.max(1.0));
        let mode = a.get("mode").and_then(|v| v.as_str()).unwrap_or("smooth");
        let k = a.get("strength").and_then(|v| v.as_f64()).unwrap_or(0.5) as f32;
        let (dx, dy) = (a.get("dx").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32, a.get("dy").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32);
        if mode == "smudge" {
            // الإصبع: يسحب الخطوط تحت الإصبع ويخلط ألوانها ويا لون الي بالنص (مثل الإصبع على الألوان)
            let d2 = |p: &Pt| (p.x - x).powi(2) + (p.y - y).powi(2);
            let near: Vec<(&Stroke, f32)> = strokes.iter().filter_map(|s| {
                let m = s.points.iter().map(d2).fold(f32::MAX, f32::min).sqrt();
                (m < r + s.width * 0.5).then(|| (s, (1.0 - m / (r + s.width * 0.5)).clamp(0.0, 1.0)))
            }).collect();
            if near.is_empty() { return Ok(json!(0)); }
            let mut acc = [0.0f32; 4]; let mut tw = 0.0;
            for (s, w) in &near {
                let c = s.fill.unwrap_or(s.color);
                for k in 0..4 { acc[k] += ((c >> (k * 8)) & 0xFF) as f32 * w; }
                tw += w;
            }
            let avg: u32 = (0..4).map(|k| (((acc[k] / tw.max(1e-6)).round().clamp(0.0, 255.0)) as u32) << (k * 8)).sum();
            let mix = |c: u32, t: f32| -> u32 { (0..4).map(|k| { let a = ((c >> (k * 8)) & 0xFF) as f32; let b = ((avg >> (k * 8)) & 0xFF) as f32; (((a + (b - a) * t).round().clamp(0.0, 255.0)) as u32) << (k * 8) }).sum() };
            let mut changed = vec![];
            for (s, w) in near {
                let t = (k * w * 0.35).clamp(0.0, 1.0);
                let points = strokeops::magnet(&s.points, x, y, r, dx * k, dy * k).unwrap_or_else(|| s.points.clone());
                changed.push(Stroke { points, color: if s.width > 0.0 { mix(s.color, t) } else { s.color }, fill: s.fill.map(|f| mix(f, t)), ..s.clone() });
            }
            let n = changed.len();
            self.exec(Command::SetStrokes { layer, strokes: changed })?;
            return Ok(json!(n));
        }
        let mut changed = vec![];
        for s in strokes {
            let np = match mode {
                "smooth" => strokeops::smooth(&s.points, s.closed, x, y, r, k),
                "magnet" => strokeops::magnet(&s.points, x, y, r, dx, dy),
                "thicken" => strokeops::thickness(&s.points, x, y, r, k * 0.3),
                "thin" => strokeops::thickness(&s.points, x, y, r, -k * 0.3),
                _ => return Err(format!("أداة غير معروفة: {mode}")),
            };
            if let Some(points) = np { changed.push(Stroke { points, ..s }); }
        }
        let n = changed.len();
        if n > 0 { self.exec(Command::SetStrokes { layer, strokes: changed })?; }
        Ok(json!(n))
    }

    /// القص: يقسم الخط الأقرب للمسة إلى خطين (أو يفتح الخط المسكّر).
    fn cut_stroke(&mut self, a: &Value) -> Result<Value, String> {
        let layer = u(a, "layer")?;
        let (cf, strokes) = self.edit_cell(layer, f(a, "frame")?)?;
        let (x, y, tol) = (f(a, "x")?, f(a, "y")?, f(a, "tol")?);
        let mut best: Option<(f32, Stroke, Vec<Vec<Pt>>)> = None;
        for s in strokes.iter().filter(|s| s.skin.is_none()) {
            if let Some(parts) = strokeops::cut(&s.points, s.closed, x, y, tol + s.width * 0.5) {
                let d = s.points.iter().map(|p| (p.x - x).powi(2) + (p.y - y).powi(2)).fold(f32::MAX, f32::min);
                if best.as_ref().map_or(true, |b| d < b.0) { best = Some((d, s.clone(), parts)); }
            }
        }
        let Some((_, s, parts)) = best else { return Err("ماكو خط قريب من اللمسة".into()) };
        let idx = strokes.iter().position(|t| t.id == s.id).unwrap_or(0);
        let items: Vec<(u32, usize, Stroke)> = parts.into_iter().enumerate()
            .map(|(k, points)| (cf, idx + k, Stroke { id: self.doc.alloc(), points, closed: false, fill: None, ..s.clone() })).collect();
        let n = items.len();
        self.exec(Command::Batch { cmds: vec![Command::RemoveStrokes { layer, ids: vec![s.id] }, Command::RestoreStrokes { layer, items }] })?;
        Ok(json!(n))
    }

    /// شكل الخط كمضلّع: المغلق/المملوء نقاطه نفسها، والخط المفتوح حدوده بسُمكه.
    fn stroke_polygon(s: &Stroke) -> Vec<[f64; 2]> {
        if (s.closed || s.fill.is_some()) && s.points.len() >= 3 {
            s.points.iter().map(|p| [p.x as f64, p.y as f64]).collect()
        } else {
            let pts: Vec<(f32, f32, f32)> = s.points.iter().map(|p| (p.x, p.y, p.p)).collect();
            stroke::outline_caps(s.brush, s.width, &pts, &[], s.flat_caps && !s.closed).into_iter().map(|(x, y)| [x as f64, y as f64]).collect()
        }
    }

    /// شكل بفتحات (أول خط = الحدود، والباقي فتحات) → خط واحد مقفول: نربط كل فتحة بالحدود بجسر بعرض صفر.
    fn bridge_holes(shape: &[Vec<[f64; 2]>]) -> Vec<Pt> {
        let mut out: Vec<[f64; 2]> = shape.first().cloned().unwrap_or_default();
        for hole in shape.iter().skip(1) {
            if hole.is_empty() || out.is_empty() { continue; }
            // أقرب نقطتين بين الحدود والفتحة
            let (mut bi, mut bj, mut bd) = (0, 0, f64::MAX);
            for (i, p) in out.iter().enumerate() { for (j, q) in hole.iter().enumerate() {
                let d = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2); if d < bd { bd = d; bi = i; bj = j; } } }
            let mut ins = vec![];
            for k in 0..=hole.len() { ins.push(hole[(bj + k) % hole.len()]); }
            ins.push(out[bi]);
            out.splice(bi + 1..bi + 1, ins);
        }
        out.into_iter().map(|p| Pt { x: p[0] as f32, y: p[1] as f32, p: 1.0 }).collect()
    }

    /// العمليات على الأشكال (مثل Flare/brainIMATE): توحيد، طرح، تقاطع، استبعاد.
    /// أول خط محدد هو الأساس، والباقي ينطبق عليه. النتيجة أشكال مملوءة بلون الأساس.
    fn shape_boolean(&mut self, a: &Value) -> Result<Value, String> {
        use i_overlay::core::fill_rule::FillRule;
        use i_overlay::core::overlay_rule::OverlayRule;
        use i_overlay::float::single::SingleFloatOverlay;
        let layer = u(a, "layer")?;
        let (cf, strokes) = self.edit_cell(layer, f(a, "frame")?)?;
        let ids: Vec<Id> = serde_json::from_value(a.get("ids").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
        let sel: Vec<&Stroke> = ids.iter().filter_map(|id| strokes.iter().find(|s| s.id == *id)).collect();
        if sel.len() < 2 { return Err("حدد شكلين على الأقل".into()); }
        if sel.iter().any(|s| s.skin.is_some()) { return Err("الأشكال المربوطة بعظام ما تنقص: فكّ ربطها أول".into()); }
        let rule = match a.get("op").and_then(|v| v.as_str()).unwrap_or("union") {
            "union" => OverlayRule::Union, "subtract" => OverlayRule::Difference,
            "intersect" => OverlayRule::Intersect, "exclude" => OverlayRule::Xor,
            o => return Err(format!("عملية غير معروفة: {o}")),
        };
        let base = sel[0];
        let mut acc: Vec<Vec<Vec<[f64; 2]>>> = vec![vec![Self::stroke_polygon(base)]];
        for s in &sel[1..] {
            let clip = vec![Self::stroke_polygon(s)];
            let subj: Vec<Vec<[f64; 2]>> = acc.iter().flatten().cloned().collect();
            acc = subj.overlay(&clip, rule, FillRule::NonZero);
        }
        let color = base.fill.unwrap_or(base.color);
        let idx = strokes.iter().position(|t| t.id == base.id).unwrap_or(0);
        let items: Vec<(u32, usize, Stroke)> = acc.iter().filter(|sh| sh.first().map_or(false, |c| c.len() >= 3)).enumerate()
            .map(|(k, sh)| (cf, idx + k, Stroke { id: self.doc.alloc(), points: Self::bridge_holes(sh), closed: true, fill: Some(color), width: 0.0, gradient: base.gradient.clone(), ..base.clone() })).collect();
        let n = items.len();
        self.exec(Command::Batch { cmds: vec![Command::RemoveStrokes { layer, ids: sel.iter().map(|s| s.id).collect() }, Command::RestoreStrokes { layer, items }] })?;
        Ok(json!(n))
    }

    /// تحويل الخط لشكل مملوء (Outline Stroke): الخط يصير شكل بلونه ينعدل مثل أي شكل.
    fn outline_stroke(&mut self, a: &Value) -> Result<Value, String> {
        let layer = u(a, "layer")?;
        let (cf, strokes) = self.edit_cell(layer, f(a, "frame")?)?;
        let ids: Vec<Id> = serde_json::from_value(a.get("ids").cloned().unwrap_or(json!([]))).map_err(|e| e.to_string())?;
        let mut rm = vec![]; let mut items = vec![];
        for (i, s) in strokes.iter().enumerate().filter(|(_, s)| ids.contains(&s.id) && s.fill.is_none() && s.skin.is_none() && s.points.len() >= 2) {
            let pts: Vec<(f32, f32, f32)> = s.points.iter().map(|p| (p.x, p.y, p.p)).collect();
            let poly: Vec<Pt> = stroke::outline_caps(s.brush, s.width, &pts, &[], s.flat_caps && !s.closed).into_iter().map(|(x, y)| Pt { x, y, p: 1.0 }).collect();
            if poly.len() < 3 { continue; }
            rm.push(s.id);
            items.push((cf, i, Stroke { id: self.doc.alloc(), points: poly, closed: true, fill: Some(s.color), width: 0.0, ..s.clone() }));
        }
        if rm.is_empty() { return Err("حدد خطوط مو مملوءة".into()); }
        let n = rm.len();
        self.exec(Command::Batch { cmds: vec![Command::RemoveStrokes { layer, ids: rm }, Command::RestoreStrokes { layer, items }] })?;
        Ok(json!(n))
    }

    /// التعبئة الذكية ويا سد الفجوات: تنحط تحت الخطوط بنفس الخلية.
    fn bucket_fill(&mut self, a: &Value) -> Result<Value, String> {
        let layer = u(a, "layer")?;
        let frame = f(a, "frame")?;
        let (cf, strokes) = self.edit_cell(layer, frame)?;
        let ctx = render::frame_ctx(&self.doc, frame);
        let l = self.doc.layer(layer).ok_or("الطبقة غير موجودة")?;
        let mut lines = vec![];
        for s in &strokes {
            if s.fill.is_some() && s.width <= 1.5 { continue; } // تعبئات سابقة ما تصير جدران
            let posed = render::posed_points(&self.doc, &ctx, l, s);
            let mut pts: Vec<(f32, f32)> = posed.iter().map(|(x, y, _)| (*x, *y)).collect();
            if s.closed && pts.len() > 2 { pts.push(pts[0]); }
            let avg_p = posed.iter().map(|p| p.2).sum::<f32>() / posed.len().max(1) as f32;
            lines.push((pts, (stroke::point_width(s.brush, s.width, avg_p) * 0.5).max(0.5)));
        }
        // التعبئة من طبقات مرجع (مثل Nemo): خطوط الطبقات الظاهرة الثانية تصير جدران، والتلوين ينحط بهالطبقة
        if a.get("ref_all").and_then(|v| v.as_bool()).unwrap_or(false) {
            let fi = frame.max(0.0) as u32;
            for ol in self.doc.layers.iter().filter(|o| o.id != layer && o.visible && o.kind == LayerKind::Draw) {
                let src = render::cell_source(&self.doc, ol);
                let Some(ci) = Document::cell_index_at(src, fi) else { continue };
                for s in &src.cells[ci].strokes {
                    if s.fill.is_some() && s.width <= 1.5 { continue; }
                    let posed = render::posed_points(&self.doc, &ctx, src, s);
                    let mut pts: Vec<(f32, f32)> = posed.iter().map(|(x, y, _)| (*x, *y)).collect();
                    if s.closed && pts.len() > 2 { pts.push(pts[0]); }
                    let avg_p = posed.iter().map(|p| p.2).sum::<f32>() / posed.len().max(1) as f32;
                    lines.push((pts, (stroke::point_width(s.brush, s.width, avg_p) * 0.5).max(0.5)));
                }
            }
        }
        if lines.is_empty() { return Err("ماكو خطوط بهالطبقة حتى أعبّي بينها".into()); }
        let gap = a.get("gap").and_then(|v| v.as_f64()).unwrap_or(8.0) as f32;
        let poly = strokeops::smart_fill(&[], &lines, self.doc.width as f32, self.doc.height as f32, (f(a, "x")?, f(a, "y")?), gap)?;
        let color = a.get("color").and_then(|v| v.as_u64()).map(|v| v as u32).ok_or("اللون مطلوب")?;
        let id = self.doc.alloc();
        let st = Stroke { id, color, width: 1.0, brush: Brush::Marker, opacity: 1.0, points: poly.iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect(), fill: Some(color), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
        // فوق التعبئات السابقة (حتى العين تبين فوق الوجه) وتحت كل الخطوط
        let at = strokes.iter().take_while(|s| s.fill.is_some() && s.width <= 1.5).count();
        self.exec(Command::RestoreStrokes { layer, items: vec![(cf, at, st)] })?;
        Ok(json!({"id": id, "points": poly.len()}))
    }

    /// تحريك عظمة مباشرة: rotate (يدور نحو الإصبع)، move (يحرّك الجذر)، ik (سلسلة).
    /// setup=true يعدّل وضع الراحة، وإلا يسجّل مفاتيح عند الإطار (Auto Key).
    fn pose(&mut self, a: &Value) -> Result<Value, String> {
        let frame = f(a, "frame")?;
        let bone = u(a, "bone")?;
        let (tx, ty) = (f(a, "x")?, f(a, "y")?);
        let mode = a.get("mode").and_then(|v| v.as_str()).unwrap_or("rotate");
        // اللمسة على الشاشة؛ إذا طبقة الشخصية ماشية نرجعها لمكان الهيكل
        let (tx, ty) = match self.doc.bone_index(bone).and_then(|i| {
            let c = render::frame_ctx(&self.doc, frame);
            let m = render::bone_carry(&self.doc, &c).get(i).copied().unwrap_or_default();
            c.turned.get(i).map_or(m, |t| m.mul(t)).invert()
        }) { Some(m) => m.apply(tx, ty), None => (tx, ty) };
        let setup = a.get("setup").and_then(|v| v.as_bool()).unwrap_or(false);
        let bi = self.doc.bone_index(bone).ok_or("العظمة غير موجودة")?;
        let before = anim::evaluate(&self.doc, frame).locals;
        let mut locals = before.clone();
        let mut reached = true;
        match mode {
            "move" => {
                let w = rig::world(&self.doc, &locals);
                let pw = self.doc.bones[bi].parent.and_then(|p| self.doc.bone_index(p)).map(|p| w[p]).unwrap_or_default();
                let (lx, ly) = pw.invert().unwrap_or_default().apply(tx, ty);
                locals[bi].x = lx;
                locals[bi].y = ly;
            }
            "ik" => {
                let chain: Vec<usize> = match self.doc.ik_chains.iter().find(|c| c.bones.last() == Some(&bone)) {
                    Some(c) => c.bones.iter().filter_map(|b| self.doc.bone_index(*b)).collect(),
                    None => match self.doc.bones[bi].parent.and_then(|p| self.doc.bone_index(p)) {
                        Some(p) => vec![p, bi],
                        None => vec![bi],
                    },
                };
                let bend = self.doc.ik_chains.iter().find(|c| c.bones.last() == Some(&bone)).map_or(0.0, |c| c.bend);
                let skip = moho_extras::bone_flags(&self.doc).no_ik;
                let chain: Vec<usize> = chain.into_iter().filter(|&i| i == bi || !skip.contains(&self.doc.bones[i].id)).collect();
                if chain.len() == 2 {
                    reached = rig::solve_two_bone(&self.doc, &mut locals, chain[0], chain[1], tx, ty, bend);
                } else {
                    reached = rig::solve_ccd(&self.doc, &mut locals, &chain, tx, ty, 12) < 2.0;
                }
            }
            _ => {
                let w = rig::world(&self.doc, &locals);
                let o = w[bi].apply(0.0, 0.0);
                let want = (ty - o.1).atan2(tx - o.0);
                let cur = w[bi].angle();
                locals[bi].rot += geom::wrap_angle(want - cur) * rig::turn_sign(&self.doc, &w, bi);
                // حدود مقلوبة (أصغر أكبر من الأكبر، تجي من بعض ملفات موهو) = بدون حد، وبدون انهيار
                if let Some([lo, hi]) = self.doc.bones[bi].limit.filter(|[lo, hi]| lo <= hi && lo.is_finite() && hi.is_finite()) {
                    locals[bi].rot = locals[bi].rot.clamp(lo, hi);
                }
            }
        }
        let fk = frame.max(0.0).round();
        let mut cmds = vec![];
        // مجموعة المفاتيح: meta["keying"] = "all" (افتراضي) | "rot" | "loc"؛ meta["keying_whole"]="1" يسجّل كل العظام.
        let keying = self.doc.meta.get("keying").cloned().unwrap_or_else(|| "all".into());
        let (key_rot, key_loc) = (keying != "loc", keying != "rot");
        let whole = self.doc.meta.get("keying_whole").map_or(false, |v| v == "1") && !setup;
        let any_changed = before.iter().zip(locals.iter()).any(|(b, n)| (b.rot - n.rot).abs() > 1e-6 || (b.x - n.x).abs() > 1e-6 || (b.y - n.y).abs() > 1e-6);
        for (i, (b, n)) in before.iter().zip(locals.iter()).enumerate() {
            let id = self.doc.bones[i].id;
            let forced = whole && any_changed;
            let changed = |x: f32, y: f32| forced || (x - y).abs() > 1e-6;
            if !(changed(b.rot, n.rot) || changed(b.x, n.x) || changed(b.y, n.y)) {
                continue;
            }
            if setup {
                let mut nb = self.doc.bones[i].clone();
                nb.rot = n.rot;
                nb.x = n.x;
                nb.y = n.y;
                cmds.push(Command::ReplaceBone { bone: nb });
            } else {
                let interp_of = |ch: Channel| {
                    self.doc
                        .tracks
                        .iter()
                        .find(|t| t.target == Target::Bone(id) && t.channel == ch)
                        .and_then(|t| t.keys.iter().find(|k| (k.frame - fk).abs() < 1e-4))
                        .map_or(Interp::Ease, |k| k.interp)
                };
                // أول مفتاح في قناة جديدة بعد الإطار 0: نثبّت وضع الراحة عند 0 حتى تظهر الحركة بينهما
                let anchor = |ch: Channel, v: f32, cmds: &mut Vec<Command>| {
                    let has = self.doc.tracks.iter().any(|t| t.target == Target::Bone(id) && t.channel == ch && !t.keys.is_empty());
                    if !has && fk > 0.0 {
                        cmds.push(Command::SetKey { target: Target::Bone(id), channel: ch, frame: 0.0, value: v, interp: Interp::Ease });
                    }
                };
                if key_rot && changed(b.rot, n.rot) {
                    anchor(Channel::Rot, b.rot, &mut cmds);
                    cmds.push(Command::SetKey { target: Target::Bone(id), channel: Channel::Rot, frame: fk, value: n.rot, interp: interp_of(Channel::Rot) });
                }
                if key_loc && (changed(b.x, n.x) || changed(b.y, n.y)) {
                    anchor(Channel::X, b.x, &mut cmds);
                    anchor(Channel::Y, b.y, &mut cmds);
                }
                if key_loc && (changed(b.x, n.x) || changed(b.y, n.y)) {
                    cmds.push(Command::SetKey { target: Target::Bone(id), channel: Channel::X, frame: fk, value: n.x, interp: interp_of(Channel::X) });
                    cmds.push(Command::SetKey { target: Target::Bone(id), channel: Channel::Y, frame: fk, value: n.y, interp: interp_of(Channel::Y) });
                }
            }
        }
        let n = cmds.len();
        if n > 0 {
            self.exec(Command::Batch { cmds })?;
        }
        Ok(json!({"changed": n, "reached": reached}))
    }

    fn auto_rig(&mut self, a: &Value) -> Result<Value, String> {
        let frame = f(a, "frame").unwrap_or(0.0);
        let mut bb: Option<(f32, f32, f32, f32)> = None;
        for l in self.doc.layers.iter().filter(|l| l.visible && l.kind == LayerKind::Draw) {
            if let Some(b) = render::strokes_bbox(&self.doc, frame, l.id, &[]) {
                bb = Some(match bb {
                    None => b,
                    Some(c) => (c.0.min(b.0), c.1.min(b.1), c.2.max(b.2), c.3.max(b.3)),
                });
            }
        }
        let (x0, y0, x1, y1) = bb.ok_or("ارسم الشخصية أولاً ثم اطلب الهيكل التلقائي")?;
        let mut scratch = self.doc.clone();
        let s = rig::suggest_humanoid(&mut scratch, x0, y0, x1, y1);
        let mut cmds: Vec<Command> = s.bones.into_iter().map(|b| Command::AddBone { bone: b }).collect();
        // ربط الخطوط تلقائياً إذا طُلب
        if a.get("bind").and_then(|v| v.as_bool()).unwrap_or(true) {
            for l in self.doc.layers.iter().filter(|l| l.visible && l.kind == LayerKind::Draw && !l.locked) {
                let ids: Vec<Id> = l.cells.iter().flat_map(|c| c.strokes.iter().map(|s| s.id)).collect();
                if !ids.is_empty() {
                    cmds.push(Command::BindStrokes { layer: l.id, ids, auto: true });
                }
            }
        }
        self.exec(Command::Batch { cmds })?;
        // ويا نفس خطوة التراجع
        joints::soften(&mut self.doc);
        Ok(json!({"confidence": s.confidence, "note": s.note}))
    }

    /// يضيف شخصية من مشروع ريشة ثاني للمشهد المفتوح (كلها: عظام، تبديل، عظام ذكية، فيزياء، حركة) كأمر واحد قابل للتراجع.
    pub fn add_character(&mut self, bytes: &[u8]) -> Result<Value, String> {
        let ch = io::decode(bytes)?;
        if ch.doc.layers.is_empty() { return Err("المشروع المختار فارغ".into()); }
        let r = compose::place_beside(&self.doc, &ch.doc);
        let (mut d, assets) = compose::compose_docs(&self.doc, &self.assets, ch.doc, &ch.assets, &r)?;
        d.frames = self.doc.frames;
        let bones = d.bones.len() - self.doc.bones.len().min(d.bones.len());
        // الأصول تنضاف قبل المستند، والقديمة تبقى حتى التراجع يلكاها
        for (k, v) in assets { self.assets.entry(k).or_insert(v); }
        self.commit_doc(d)?;
        Ok(serde_json::json!({"bones": bones, "scale": r.scale, "place": r.place}))
    }

    pub fn save_bytes(&mut self) -> Result<Vec<u8>, String> {
        self.history.commit();
        io::encode(&self.doc, &self.assets, APP_VERSION)
    }

    /// وضعية كل الممثلين هاللحظة فوق المشهد.
    pub(crate) fn show_live(&mut self, t: f32) {
        let mut l = self.performers.iter().filter_map(|p| p.goal.as_ref()).fold(perform::Live::default(), |l, g| l.join(&g.1));
        l.t = t;
        self.doc.live = Some(Box::new(l));
        self.revision += 1;
    }

    /// لقطة مستقلة للحفظ: الكتابة على القرص تصير بدون ما تحجز المحرك (الشاشة تبقى تشتغل).
    pub fn save_job(&mut self) -> (Document, HashMap<Id, Vec<u8>>, u64) {
        self.history.commit();
        (self.doc.clone(), self.assets.clone(), self.revision)
    }

    pub fn save_to(&mut self, path: &std::path::Path) -> Result<(), String> {
        let bytes = self.save_bytes()?;
        io::save_atomic(path, &bytes)?;
        self.saved_revision = self.revision;
        Ok(())
    }
}

fn put_key_i(tracks: &mut Vec<Track>, target: Target, ch: Channel, frame: f32, value: f32, interp: Interp) {
    let t = match tracks.iter().position(|t| t.target == target && t.channel == ch) {
        Some(i) => &mut tracks[i],
        None => { tracks.push(Track { target, channel: ch, keys: vec![] }); tracks.last_mut().unwrap() }
    };
    t.keys.retain(|k| (k.frame - frame).abs() > 1e-4);
    t.keys.push(Key { frame, value, interp });
    t.keys.sort_by(|a, b| a.frame.fcmp(&b.frame));
}

fn put_key(tracks: &mut Vec<Track>, target: Target, ch: Channel, frame: f32, value: f32) {
    put_key_i(tracks, target, ch, frame, value, Interp::Ease)
}

impl Engine {
    fn library(&self, key: &str) -> Vec<Value> {
        self.doc.meta.get(key).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }
    fn library_map(&self, key: &str) -> serde_json::Map<String, Value> {
        self.doc.meta.get(key).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }
    fn set_library(&mut self, key: &str, v: &[Value]) {
        self.doc.meta.insert(key.into(), serde_json::to_string(v).unwrap_or_default());
        self.revision += 1;
    }
}
