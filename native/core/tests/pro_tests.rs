//! حالة العظام وأدوات الاستوديو: كل ميزة تنختبر على نتيجتها الفعلية.
use risha_core::model::*;
use risha_core::{anim, render, rig, Engine};
use serde_json::{json, Value};
use std::f32::consts::PI;

fn bone(d: &mut Document, name: &str, parent: Option<Id>, x: f32, y: f32, rot: f32, len: f32) -> Id {
    let id = d.alloc();
    let mut b = Bone::new(id, name, parent, x, y, rot, len);
    b.parent = parent;
    d.bones.push(b);
    id
}

/// ذراع من عظمتين أفقية تبدي من (100,200)، ووياها خط مربوط بيها.
fn arm() -> (Engine, Id, Id, Id) {
    let mut d = Document::new("t", 600, 400, 24, 60);
    d.layers.clear();
    let a = bone(&mut d, "upper", None, 100.0, 200.0, 0.0, 100.0);
    let b = bone(&mut d, "fore", Some(a), 100.0, 0.0, 0.3, 100.0);
    let l = d.alloc();
    let s = d.alloc();
    let points: Vec<Value> = (0..=20).map(|i| json!({"x": 100.0 + 10.0 * i as f32, "y": 200.0, "p": 1.0})).collect();
    let layer: Layer = serde_json::from_value(json!({"id": l, "name": "ذراع", "kind": "draw", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal",
        "cells": [{"frame": 0, "strokes": [{"id": s, "color": 0xFF333333u32, "width": 10.0, "brush": "ink", "opacity": 1.0, "points": points}]}]})).unwrap();
    d.layers.push(layer);
    let e = open(&d);
    (e, a, b, l)
}

fn open(d: &Document) -> Engine { Engine::from_bytes(&risha_core::io::encode(d, &Default::default(), "t").unwrap()).unwrap().0 }
fn reopen(e: &Engine) -> Engine { Engine::from_bytes(&risha_core::io::encode(&e.doc, &e.assets, "t").unwrap()).unwrap().0 }
fn call(e: &mut Engine, m: &str, a: Value) -> Value { e.call(m, &a).unwrap_or_else(|x| panic!("{m}: {x}")) }
fn tip(d: &Document, f: f32, b: Id) -> (f32, f32) { let i = d.bone_index(b).unwrap(); rig::world(d, &anim::evaluate(d, f).locals)[i].apply(d.bones[i].length, 0.0) }
fn key(e: &mut Engine, b: Id, ch: &str, f: f32, v: f32) {
    e.exec(serde_json::from_value(json!({"op": "set_key", "target": {"type": "bone", "id": b}, "channel": ch, "frame": f, "value": v, "interp": {"kind": "linear"}})).unwrap()).unwrap();
}
fn drawn(d: &Document, f: f32) -> Vec<f32> { let ctx = render::frame_ctx(d, f); let l = &d.layers[0]; render::posed_points(d, &ctx, l, &l.cells[0].strokes[0]).iter().flat_map(|p| [p.0, p.1]).collect() }
fn near(a: (f32, f32), b: (f32, f32), t: f32) -> bool { (a.0 - b.0).hypot(a.1 - b.1) < t }

#[test]
fn hiding_a_bone_is_visual_only() {
    let (mut e, a, b, l) = arm();
    for x in [a, b] { let _ = x; }
    call(&mut e, "paint_weights", json!({"layer": l, "bone": b, "x": 260.0, "y": 215.0, "radius": 120.0, "strength": 1.0}));
    key(&mut e, b, "rot", 0.0, 0.3);
    key(&mut e, b, "rot", 20.0, 1.2);
    let before = (drawn(&e.doc, 20.0), tip(&e.doc, 20.0, b));
    call(&mut e, "drawer_hide", json!({"bones": [b], "hide": true}));
    assert!(e.doc.bone(b).unwrap().hidden && !e.doc.bone(b).unwrap().locked);
    assert_eq!(e.doc.bone(b).unwrap().parent, Some(a));
    assert_eq!((drawn(&e.doc, 20.0), tip(&e.doc, 20.0, b)), before, "الإخفاء ما يغير الحركة");
    let st = call(&mut e, "bone_status", json!({}));
    let st = st.as_array().unwrap();
    assert_eq!(st.len(), 2);
    assert_eq!((st[0]["id"].as_u64(), st[1]["depth"].as_u64(), st[1]["hidden"].as_bool()), (Some(a), Some(1), Some(true)));
    // ينحفظ ويا المشروع
    let mut r = reopen(&e);
    assert!(r.doc.bone(b).unwrap().hidden);
    assert_eq!(drawn(&r.doc, 20.0), before.0);
    // تراجع وإعادة
    call(&mut e, "undo", json!({}));
    assert!(!e.doc.bone(b).unwrap().hidden);
    call(&mut e, "redo", json!({}));
    assert!(e.doc.bone(b).unwrap().hidden);
    call(&mut r, "drawer_hide", json!({"bones": [b], "hide": false}));
    assert!(!r.doc.bone(b).unwrap().hidden);
}

#[test]
fn weights_paint_follows_and_converts_rigid_layer() {
    let (mut e, a, b, l) = arm();
    e.doc.layers[0].bone = Some(a);
    let n = call(&mut e, "paint_weights", json!({"layer": l, "bone": b, "x": 300.0, "y": 200.0, "radius": 90.0, "strength": 1.0})).as_u64().unwrap();
    assert!(n > 2);
    assert!(e.doc.layers[0].bone.is_none());
    let map = call(&mut e, "weight_map", json!({"layer": l, "bone": b}));
    let map = map.as_array().unwrap();
    assert!(map.iter().any(|p| p[2].as_f64().unwrap() > 0.8) && map.iter().any(|p| p[2].as_f64().unwrap() == 0.0));
    call(&mut e, "weights_op", json!({"layer": l, "op": "smooth"}));
    call(&mut e, "weights_op", json!({"layer": l, "op": "normalize"}));
}

#[test]
fn ik_fk_switch_keeps_the_pose_and_pole_picks_side() {
    let (mut e, a, b, _) = arm();
    let c = call(&mut e, "ik_make", json!({"bone": b})).as_u64().unwrap();
    let p0 = tip(&e.doc, 10.0, b);
    call(&mut e, "ikfk_set", json!({"chain": c, "ik": 1.0, "frame": 10}));
    assert!(near(tip(&e.doc, 10.0, b), p0, 2.0), "{:?} {:?}", tip(&e.doc, 10.0, b), p0);
    let target = e.doc.fx.iter().find_map(|f| match f { risha_core::fx::Fx::IkPin { target, .. } => Some(*target), _ => None }).unwrap();
    key(&mut e, target, "x", 10.0, 230.0);
    key(&mut e, target, "y", 10.0, 260.0);
    assert!(near(tip(&e.doc, 10.0, b), (230.0, 260.0), 2.0));
    let posed = tip(&e.doc, 20.0, b);
    call(&mut e, "ikfk_set", json!({"chain": c, "ik": 0.0, "frame": 20}));
    assert!(near(tip(&e.doc, 20.0, b), posed, 2.0), "التحويل لـFK بدون قفزة");
    call(&mut e, "ik_pole", json!({"chain": c, "on": true, "frame": 5}));
    let pole = e.doc.fx.iter().find_map(|f| match f { risha_core::fx::Fx::IkPin { pole, .. } => *pole, _ => None }).unwrap();
    let elbow = |d: &Document| tip(d, 5.0, a);
    call(&mut e, "ikfk_set", json!({"chain": c, "ik": 1.0, "frame": 5}));
    key(&mut e, pole, "y", 0.0, 50.0);
    let up = elbow(&e.doc);
    key(&mut e, pole, "y", 0.0, 380.0);
    let down = elbow(&e.doc);
    assert!(up.1 < down.1 - 5.0, "القطب يحدد جهة الكوع {up:?} {down:?}");
}

#[test]
fn pin_holds_the_tip_while_parent_moves() {
    let (mut e, a, b, _) = arm();
    let p = tip(&e.doc, 0.0, b);
    call(&mut e, "pin_bone", json!({"bone": b, "frame": 0}));
    key(&mut e, a, "rot", 0.0, 0.0);
    key(&mut e, a, "rot", 30.0, 0.35);
    assert!(near(tip(&e.doc, 30.0, b), p, 3.0), "{:?} {p:?}", tip(&e.doc, 30.0, b));
    call(&mut e, "unpin_bone", json!({"bone": b}));
    assert!(!near(tip(&e.doc, 30.0, b), p, 3.0));
}

#[test]
fn delayed_follow_lags_behind() {
    let (mut e, a, b, _) = arm();
    key(&mut e, a, "rot", 0.0, 0.0);
    key(&mut e, a, "rot", 10.0, 1.0);
    call(&mut e, "delayed_follow", json!({"bone": a, "delay": 5.0}));
    let rot = |d: &Document, f| anim::evaluate(d, f).locals[d.bone_index(b).unwrap()].rot;
    assert!((rot(&e.doc, 5.0) - 0.3).abs() < 0.01);
    assert!((rot(&e.doc, 10.0) - 0.8).abs() < 0.01);
    assert!((rot(&e.doc, 30.0) - 1.3).abs() < 0.01);
}

#[test]
fn attribute_stick_and_switch_drive() {
    let (mut e, a, _, l) = arm();
    let c = call(&mut e, "attr_bind", json!({"layer": l, "channel": "opacity", "min": 0.0, "max": 1.0, "name": "شفافية"})).as_u64().unwrap();
    let op = |d: &Document| anim::evaluate(d, 0.0).layer_opacity[0];
    call(&mut e, "controller_release", json!({"id": c, "x": -1.0, "y": 0.0}));
    assert!(op(&e.doc) < 0.01, "{}", op(&e.doc));
    call(&mut e, "controller_release", json!({"id": c, "x": 1.0, "y": 0.0}));
    assert!(op(&e.doc) > 0.99);
    let _ = a;
}

#[test]
fn animation_layer_records_offsets_and_mixes() {
    let (mut e, a, _, _) = arm();
    key(&mut e, a, "rot", 0.0, 0.2);
    let id = call(&mut e, "anim_layer_add", json!({"name": "إضافية"})).as_u64().unwrap();
    key(&mut e, a, "rot", 30.0, 0.9);
    let rot = |d: &Document, f| anim::evaluate(d, f).locals[0].rot;
    assert!((rot(&e.doc, 30.0) - 0.9).abs() < 0.01, "{}", rot(&e.doc, 30.0));
    assert!((rot(&e.doc, 0.0) - 0.2).abs() < 0.01, "الأساس ما تغير");
    assert_eq!(e.doc.tracks.iter().map(|t| t.keys.len()).sum::<usize>(), 1);
    call(&mut e, "update_strip", json!({"id": id, "muted": true}));
    assert!((rot(&e.doc, 30.0) - 0.2).abs() < 0.01);
    call(&mut e, "update_strip", json!({"id": id, "muted": false, "influence": 0.5}));
    assert!((rot(&e.doc, 30.0) - 0.55).abs() < 0.01);
    call(&mut e, "update_strip", json!({"id": id, "influence": 1.0, "fade_in": 60.0}));
    assert!(rot(&e.doc, 30.0) < 0.8 && rot(&e.doc, 30.0) > 0.3);
}

#[test]
fn graph_editor_loop_and_shift() {
    let (mut e, a, _, _) = arm();
    key(&mut e, a, "rot", 0.0, 0.0);
    key(&mut e, a, "rot", 12.0, 1.0);
    let t = json!({"type": "bone", "id": a});
    let g = call(&mut e, "graph_get", json!({"target": t, "channel": "rot"}));
    assert_eq!(g["keys"].as_array().unwrap().len(), 2);
    call(&mut e, "graph_set", json!({"target": t, "channel": "rot", "keys": [{"frame": 0.0, "value": 0.0, "interp": {"kind": "ease"}}, {"frame": 6.0, "value": 2.0, "interp": {"kind": "linear"}}]}));
    assert_eq!(e.doc.tracks[0].keys[1].value, 2.0);
    call(&mut e, "loop_make", json!({"from": 0, "to": 24}));
    assert!(call(&mut e, "loop_check", json!({"from": 0, "to": 24}))["deg"].as_f64().unwrap() < 0.1);
    assert!((anim::evaluate(&e.doc, 30.0).locals[0].rot - anim::evaluate(&e.doc, 6.0).locals[0].rot).abs() < 0.01);
    call(&mut e, "keys_shift", json!({"from": 0, "to": 24, "factor": 2.0}));
    assert_eq!(e.doc.tracks[0].keys.last().unwrap().frame, 48.0);
}

#[test]
fn mesh_edit_adaptive_and_old_files_load() {
    let mut d = Document::new("m", 400, 400, 24, 60);
    d.layers.clear();
    let a = bone(&mut d, "u", None, 50.0, 200.0, 0.0, 150.0);
    let b = bone(&mut d, "f", Some(a), 150.0, 0.0, 0.0, 150.0);
    let img = d.alloc();
    d.assets.push(AssetRef { id: img, name: "i.png".into(), mime: "image/png".into(), width: 300, height: 100 });
    let l = d.alloc();
    let layer: Layer = serde_json::from_value(json!({"id": l, "name": "ص", "kind": "image", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal",
        "image": {"asset": img, "x": 50.0, "y": 150.0, "sx": 1.0, "sy": 1.0, "rot": 0.0, "region": 0, "regions": [[0.0, 0.0, 300.0, 100.0]]}})).unwrap();
    d.layers.push(layer);
    let mut e = Engine::new(d);
    call(&mut e, "mesh_bind", json!({"layer": l, "cols": 6, "rows": 2}));
    let n = |e: &Engine| e.doc.layers[0].image.as_ref().unwrap().mesh.as_ref().unwrap().rest.len();
    assert_eq!(n(&e), 21);
    call(&mut e, "mesh_move", json!({"layer": l, "index": 0, "dx": -20.0, "dy": -10.0}));
    let p = call(&mut e, "mesh_points", json!({"layer": l}));
    assert!((p["points"][0][0].as_f64().unwrap() + 120.0).abs() < 1.0, "{p}");
    call(&mut e, "mesh_pin", json!({"layer": l, "index": 3}));
    call(&mut e, "mesh_line", json!({"layer": l, "x": 120.0, "y": 200.0, "axis": "col"}));
    assert_eq!(n(&e), 24);
    call(&mut e, "mesh_line", json!({"layer": l, "x": 120.0, "y": 200.0, "axis": "col", "remove": true}));
    assert_eq!(n(&e), 21);
    let s = call(&mut e, "mesh_adaptive", json!({"layer": l}));
    assert!(s["cols"].as_u64().unwrap() > 8, "{s}");
    call(&mut e, "mesh_relax", json!({"layer": l}));
    assert!(!render::draw_list(&e.doc, 0.0, None).is_empty());
    assert_eq!(e.doc.bones.len(), 2);
    let _ = b;
}

#[test]
fn old_documents_still_load_without_new_fields() {
    let (e, ..) = arm();
    let v = serde_json::to_value(&e.doc).unwrap();
    let text = v.to_string();
    for k in ["\"lane\"", "\"fade_in\"", "\"us\"", "\"under\"", "\"drives\"", "\"delay\"", "\"blend_at\""] {
        assert!(!text.contains(k), "مشروع بدون الميزات الجديدة ما ينكتب بيه {k}");
    }
    let _: Document = serde_json::from_value(v).unwrap();
    let _ = PI;
}

/// تصدير إضافة موهو: يطلع سكربت وبيانات بيها العظام والنقاط والأشكال، والعصا تنخبز بمفاتيح.
#[test]
fn moho_lua_package_has_bones_points_and_shapes() {
    use std::io::Read;
    let mut d = Document::new("ذراع", 400, 200, 12, 5);
    let (a, lid, sid) = (d.alloc(), d.alloc(), d.alloc());
    d.bones.push(Bone::new(a, "ذراع", None, 100.0, 100.0, 0.0, 80.0));
    d.layers.clear();
    let layer: Layer = serde_json::from_value(serde_json::json!({"id": lid, "name": "رسم", "kind": "draw", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal", "bone": a,
        "cells": [{"frame": 0, "strokes": [{"id": sid, "color": 0xFF000000u32, "fill": 0xFFFF0000u32, "closed": true, "width": 4.0, "brush": "ink", "opacity": 1.0,
            "points": [{"x": 100.0, "y": 90.0, "p": 1.0}, {"x": 180.0, "y": 90.0, "p": 1.0}, {"x": 180.0, "y": 110.0, "p": 1.0}, {"x": 100.0, "y": 110.0, "p": 1.0}]}]}]})).unwrap();
    d.layers.push(layer);
    d.tracks.push(Track { target: Target::Bone(a), channel: Channel::Rot, keys: vec![Key { frame: 0.0, value: 0.0, interp: Interp::Linear }, Key { frame: 4.0, value: 1.0, interp: Interp::Linear }] });
    let ex = risha_core::moho_lua::export(&d, |_| {}).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(ex.bytes)).unwrap();
    let mut data = String::new();
    z.by_name("character.rsm").unwrap().read_to_string(&mut data).unwrap();
    assert!(z.by_name("scripts/tool/rs_risha_import.lua").is_ok());
    if let Ok(p) = std::env::var("RSM_OUT") { std::fs::write(p, &data).unwrap(); }
    assert!(data.starts_with("RISHAMOHO\t1\nDOC\t400\t200\t12\t5\n"));
    assert!(data.contains("BONE\tذراع\t-1\t0.8"), "{data}");
    assert_eq!(data.lines().filter(|l| l.starts_with("P\t")).count(), 4);
    assert!(data.contains("SHAPE\t1\t1\t0\t4\t1.0000\t0.0000\t0.0000\t1.0000"), "{data}");
    assert!(data.lines().filter(|l| l.starts_with("BA\t")).count() >= 2);
}

/// ملف موهو لازم zip عادي (بدون ZIP64) ورأسه يبدي بـ mime_type مثل ملفاته الأصلية.
#[test]
fn moho_file_is_a_plain_zip_with_the_header_first() {
    use std::io::Read;
    let mut d = Document::new("عظمة", 400, 200, 12, 3);
    let (a, sid) = (d.alloc(), d.alloc());
    d.bones.push(Bone::new(a, "ذراع", None, 100.0, 100.0, 0.0, 80.0));
    let s: risha_core::model::Stroke = serde_json::from_value(serde_json::json!({"id": sid, "color": 0xFF000000u32, "width": 4.0, "brush": "ink", "opacity": 1.0, "points": [{"x": 100.0, "y": 90.0, "p": 1.0}, {"x": 180.0, "y": 90.0, "p": 1.0}]})).unwrap();
    d.layers[0].cells = serde_json::from_value(serde_json::json!([{"frame": 0, "strokes": [s]}])).unwrap();
    d.layers[0].bone = Some(a);
    let ex = risha_core::moho_bones::export(&d, |_| {}).unwrap();
    assert_eq!(u16::from_le_bytes([ex.bytes[4], ex.bytes[5]]), 20, "ZIP version needed");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(ex.bytes)).unwrap();
    let mut t = String::new();
    z.by_name("Project.mohoproj").unwrap().read_to_string(&mut t).unwrap();
    assert!(t.starts_with("{\"mime_type\":\"application/x-vnd.lm_mohodoc\",\"version\":1045,"), "{}", &t[..120]);
}

#[test]
fn angle_switch_chain_spring_shake_and_deformer_guard() {
    let (mut e, a, b, l) = arm();
    let sw = call(&mut e, "spring_chain", json!({"bone": a, "part": "hair"}));
    assert_eq!(sw.as_u64(), Some(2), "زنبرك لكل عظمة بالسلسلة");
    assert_eq!(e.doc.fx.len(), 2);
    call(&mut e, "spring_chain", json!({"bone": a, "on": false}));
    assert!(e.doc.fx.is_empty());
    call(&mut e, "shake_preset", json!({"kind": "quake", "frame": 4}));
    assert_eq!(e.doc.fx.len(), 1);
    call(&mut e, "shake_preset", json!({"kind": "off", "frame": 4}));
    assert!(e.doc.fx.is_empty());
    // طبقة بلا قفص تشويه ما تصير أب
    assert!(e.call("deformer_set", &json!({"layer": l, "under": l})).is_err());
    assert!(e.call("smart_gain", &json!({"bone": b, "gain": 2.0})).is_err(), "مو عظمة ذكية");
}
