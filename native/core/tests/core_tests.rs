use risha_core::anim::*;
use risha_core::command::*;
use risha_core::geom::*;
use risha_core::model::*;
use risha_core::*;
use serde_json::json;

fn line(x0: f32, y0: f32, x1: f32, y1: f32, n: usize) -> Vec<Pt> {
    (0..n).map(|i| {
        let t = i as f32 / (n - 1) as f32;
        Pt { x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t, p: 1.0 }
    }).collect()
}

fn stroke(pts: Vec<Pt>) -> Stroke {
    Stroke { id: 0, color: 0xFF000000, width: 6.0, brush: Brush::Pen, opacity: 1.0, points: pts, fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

fn bone(id: Id, parent: Option<Id>, x: f32, y: f32, rot: f32, len: f32) -> Bone {
    Bone::new(id, &format!("b{id}"), parent, x, y, rot, len)
}

fn engine() -> Engine {
    Engine::new(Document::new("اختبار", 800, 600, 24, 48))
}

fn first_layer(e: &Engine) -> Id {
    e.doc.layers[0].id
}

#[test]
fn affine_inverse_roundtrip() {
    let m = Affine::trs(10.0, -4.0, 0.7, 2.0, 0.5);
    let inv = m.invert().unwrap();
    let (x, y) = m.apply(3.0, 9.0);
    let (bx, by) = inv.apply(x, y);
    assert!((bx - 3.0).abs() < 1e-4 && (by - 9.0).abs() < 1e-4);
    assert!(Affine::scale(0.0, 1.0).invert().is_none());
}

#[test]
fn add_stroke_undo_redo() {
    let mut e = engine();
    let l = first_layer(&e);
    let r = e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 100., 0., 10))] }).unwrap();
    let id = r["ids"][0].as_u64().unwrap();
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 1);
    assert!(e.history.undo(&mut e.doc).unwrap());
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 0);
    assert!(e.history.redo(&mut e.doc).unwrap());
    assert_eq!(e.doc.layers[0].cells[0].strokes[0].id, id);
}

#[test]
fn invalid_points_rejected_without_change() {
    let mut e = engine();
    let l = first_layer(&e);
    let bad = stroke(vec![Pt { x: f32::NAN, y: 0.0, p: 1.0 }]);
    assert!(e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![bad] }).is_err());
    assert!(e.doc.layers[0].cells[0].strokes.is_empty());
    assert!(e.history.undo.is_empty());
}

#[test]
fn locked_layer_cannot_be_drawn() {
    let mut e = engine();
    let l = first_layer(&e);
    e.exec(Command::SetLayer { id: l, name: None, visible: None, locked: Some(true), opacity: None, blend: None, bone: None, clip: None, clip_invert: None }).unwrap();
    assert!(e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 10., 0., 3))] }).is_err());
}

#[test]
fn batch_failure_rolls_back() {
    let mut e = engine();
    let before = e.doc.clone();
    let r = e.exec(Command::Batch { cmds: vec![
        Command::AddLayer { name: "x".into(), index: None },
        Command::RemoveLayer { id: 9999 },
    ] });
    assert!(r.is_err());
    // next_id قد يتقدم لكن المحتوى نفسه
    assert_eq!(e.doc.layers, before.layers);
}

#[test]
fn transaction_groups_into_one_undo() {
    let mut e = engine();
    let l = first_layer(&e);
    e.history.begin();
    for i in 0..5 {
        e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., i as f32, 10., i as f32, 3))] }).unwrap();
    }
    e.history.commit();
    assert_eq!(e.history.undo.len(), 1);
    e.history.undo(&mut e.doc).unwrap();
    assert!(e.doc.layers[0].cells[0].strokes.is_empty());
}

#[test]
fn remove_and_restore_strokes_keep_order() {
    let mut e = engine();
    let l = first_layer(&e);
    let mut ids = vec![];
    for i in 0..4 {
        let r = e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., i as f32, 10., i as f32, 3))] }).unwrap();
        ids.push(r["ids"][0].as_u64().unwrap());
    }
    e.exec(Command::RemoveStrokes { layer: l, ids: vec![ids[0], ids[2]] }).unwrap();
    e.history.undo(&mut e.doc).unwrap();
    let now: Vec<Id> = e.doc.layers[0].cells[0].strokes.iter().map(|s| s.id).collect();
    assert_eq!(now, ids);
}

#[test]
fn frame_by_frame_cells_hold() {
    let mut e = engine();
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 10., 0., 3))] }).unwrap();
    e.exec(Command::AddCell { layer: l, frame: 6, copy: false }).unwrap();
    e.exec(Command::AddStrokes { layer: l, frame: 7, strokes: vec![stroke(line(0., 5., 10., 5., 3)), stroke(line(0., 9., 10., 9., 3))] }).unwrap();
    let lay = &e.doc.layers[0];
    assert_eq!(lay.cells[Document::cell_index_at(lay, 3).unwrap()].strokes.len(), 1);
    assert_eq!(lay.cells[Document::cell_index_at(lay, 20).unwrap()].strokes.len(), 2);
    // نسخ الخلية
    e.exec(Command::AddCell { layer: l, frame: 12, copy: true }).unwrap();
    let lay = &e.doc.layers[0];
    let c12 = &lay.cells[Document::cell_index_at(lay, 12).unwrap()];
    assert_eq!(c12.strokes.len(), 2);
    let c6 = &lay.cells[Document::cell_index_at(lay, 6).unwrap()];
    assert_ne!(c12.strokes[0].id, c6.strokes[0].id, "النسخ تأخذ معرّفات جديدة");
}

#[test]
fn keyframe_interpolation_linear_ease_step() {
    let keys = vec![
        Key { frame: 0.0, value: 0.0, interp: Interp::Linear },
        Key { frame: 10.0, value: 10.0, interp: Interp::Step },
        Key { frame: 20.0, value: 30.0, interp: Interp::Ease },
    ];
    assert!((sample(&keys, 5.0, false).unwrap() - 5.0).abs() < 1e-5);
    assert_eq!(sample(&keys, 15.0, false).unwrap(), 10.0);
    assert_eq!(sample(&keys, -3.0, false).unwrap(), 0.0);
    assert_eq!(sample(&keys, 99.0, false).unwrap(), 30.0);
    let mid = Key { frame: 0.0, value: 0.0, interp: Interp::Ease };
    let v = sample(&[mid, Key { frame: 10.0, value: 10.0, interp: Interp::Ease }], 5.0, false).unwrap();
    assert!((v - 5.0).abs() < 1e-4);
    // الدوران يأخذ أقصر طريق
    let a = [Key { frame: 0.0, value: 3.0, interp: Interp::Linear }, Key { frame: 10.0, value: -3.0, interp: Interp::Linear }];
    let mid = sample(&a, 5.0, true).unwrap();
    assert!(mid.abs() > 3.0, "يلف عبر π وليس عبر الصفر: {mid}");
}

#[test]
fn godot_ease_matches_reference_points() {
    assert!((godot_ease(0.5, 1.0) - 0.5).abs() < 1e-6);
    assert!((godot_ease(0.5, 2.0) - 0.25).abs() < 1e-6);
    assert!((godot_ease(0.5, 0.5) - 0.75).abs() < 1e-6);
    assert!((godot_ease(0.25, -2.0) - 0.125).abs() < 1e-6);
}

#[test]
fn setkey_undo_restores_previous_value() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 100., 100., 0., 50.) }).unwrap();
    let b = e.doc.bones[0].id;
    let t = Target::Bone(b);
    e.exec(Command::SetKey { target: t, channel: Channel::Rot, frame: 4.0, value: 1.0, interp: Interp::Linear }).unwrap();
    e.exec(Command::SetKey { target: t, channel: Channel::Rot, frame: 4.0, value: 2.0, interp: Interp::Linear }).unwrap();
    assert_eq!(e.doc.tracks[0].keys.len(), 1);
    e.history.undo(&mut e.doc).unwrap();
    assert_eq!(e.doc.tracks[0].keys[0].value, 1.0);
    e.history.undo(&mut e.doc).unwrap();
    assert!(e.doc.tracks.is_empty());
}

#[test]
fn cyclic_parent_rejected() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 0., 0., 0., 10.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 10., 0., 0., 10.) }).unwrap();
    let b = e.doc.bones[1].id;
    let mut na = e.doc.bones[0].clone();
    na.parent = Some(b);
    assert!(e.exec(Command::ReplaceBone { bone: na }).is_err());
    assert!(e.doc.validate().is_ok());
}

#[test]
fn fk_world_and_rigid_layer_binding() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 100., 100., 0., 50.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 50., 0., 0., 50.) }).unwrap();
    let b = e.doc.bones[1].id;
    let w = rig::world(&e.doc, &rig::rest_locals(&e.doc));
    let (x, y) = w[1].apply(50.0, 0.0);
    assert!((x - 200.0).abs() < 1e-3 && (y - 100.0).abs() < 1e-3);
    // طبقة مربوطة بالعظمة الثانية تتبع دورانها
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(vec![Pt { x: 200., y: 100., p: 1. }, Pt { x: 210., y: 100., p: 1. }])] }).unwrap();
    e.exec(Command::SetLayer { id: l, name: None, visible: None, locked: None, opacity: None, blend: None, bone: Some(Some(b)), clip: None, clip_invert: None }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(a), channel: Channel::Rot, frame: 0.0, value: std::f32::consts::FRAC_PI_2, interp: Interp::Linear }).unwrap();
    let ctx = render::frame_ctx(&e.doc, 0.0);
    let pts = render::posed_points(&e.doc, &ctx, &e.doc.layers[0], &e.doc.layers[0].cells[0].strokes[0]);
    // طرف السلسلة ينتقل من (200,100) إلى (100,200)
    assert!((pts[0].0 - 100.0).abs() < 1e-2 && (pts[0].1 - 200.0).abs() < 1e-2, "{:?}", pts[0]);
}

#[test]
fn two_bone_ik_reaches_target_and_reports_unreachable() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 0., 0., 0., 100.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 100., 0., 0., 100.) }).unwrap();
    let mut locals = rig::rest_locals(&e.doc);
    assert!(rig::solve_two_bone(&e.doc, &mut locals, 0, 1, 120.0, 80.0, 1.0));
    let w = rig::world(&e.doc, &locals);
    let tip = w[1].apply(100.0, 0.0);
    assert!(dist2(tip.0, tip.1, 120.0, 80.0).sqrt() < 0.05, "{tip:?}");
    let mut locals = rig::rest_locals(&e.doc);
    assert!(!rig::solve_two_bone(&e.doc, &mut locals, 0, 1, 500.0, 0.0, 1.0));
    let w = rig::world(&e.doc, &locals);
    assert!(w.iter().all(|m| m.is_finite()), "لا NaN عند هدف بعيد");
}

#[test]
fn ccd_chain_converges() {
    let mut e = engine();
    let mut parent = None;
    for i in 0..4 {
        e.exec(Command::AddBone { bone: bone(0, parent, if i == 0 { 0. } else { 40. }, 0., 0., 40.) }).unwrap();
        parent = Some(e.doc.bones[i].id);
    }
    let mut locals = rig::rest_locals(&e.doc);
    let err = rig::solve_ccd(&e.doc, &mut locals, &[0, 1, 2, 3], 60.0, 90.0, 30);
    assert!(err < 1.0, "{err}");
}

#[test]
fn auto_weights_normalized() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 0., 0., 0., 100.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 100., 0., 0., 100.) }).unwrap();
    let rest = rig::world(&e.doc, &rig::rest_locals(&e.doc));
    let w = rig::auto_weights(&e.doc, &rest, &line(0., 5., 200., 5., 21)).unwrap();
    for s in &w {
        assert!((s.w0 + s.w1 - 1.0).abs() < 1e-5);
    }
    // قرب البداية ينتمي للأولى، قرب النهاية للثانية
    assert_eq!(w[0].b0, a);
    assert_eq!(w[20].b0, e.doc.bones[1].id);
}

#[test]
fn skinned_stroke_bends_smoothly() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 0., 0., 0., 100.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 100., 0., 0., 100.) }).unwrap();
    let b = e.doc.bones[1].id;
    let l = first_layer(&e);
    let r = e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 200., 0., 41))] }).unwrap();
    let id = r["ids"][0].as_u64().unwrap();
    e.exec(Command::BindStrokes { layer: l, ids: vec![id], auto: true }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: 0.0, value: 1.2, interp: Interp::Linear }).unwrap();
    let ctx = render::frame_ctx(&e.doc, 0.0);
    let pts = render::posed_points(&e.doc, &ctx, &e.doc.layers[0], &e.doc.layers[0].cells[0].strokes[0]);
    assert!(pts[0].0.abs() < 1e-3, "الجذر ثابت");
    assert!(pts[40].1 > 50.0, "الطرف يدور: {:?}", pts[40]);
    // لا قفزات كبيرة بين نقاط متتالية
    for w in pts.windows(2) {
        assert!(dist2(w[0].0, w[0].1, w[1].0, w[1].1).sqrt() < 15.0);
    }
    // التراجع يفك الربط
    e.history.undo(&mut e.doc).unwrap();
    e.history.undo(&mut e.doc).unwrap();
    assert!(e.doc.layers[0].cells[0].strokes[0].skin.is_none());
}

#[test]
fn remove_bone_reparents_children_and_undo_restores() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 10., 10., 0.3, 50.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 50., 0., 0.4, 50.) }).unwrap();
    e.exec(Command::AddBone { bone: bone(0, Some(e.doc.bones[1].id), 50., 0., 0.2, 50.) }).unwrap();
    let before = rig::world(&e.doc, &rig::rest_locals(&e.doc));
    let mid = e.doc.bones[1].id;
    e.exec(Command::RemoveBone { id: mid }).unwrap();
    assert_eq!(e.doc.bones.len(), 2);
    let after = rig::world(&e.doc, &rig::rest_locals(&e.doc));
    let (x0, y0) = before[2].apply(0., 0.);
    let (x1, y1) = after[1].apply(0., 0.);
    assert!(dist2(x0, y0, x1, y1) < 1e-3, "الابن يبقى بمكانه");
    e.history.undo(&mut e.doc).unwrap();
    assert_eq!(e.doc.bones.len(), 3);
}

#[test]
fn erase_splits_stroke_and_undo() {
    let mut e = engine();
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 100., 0., 51))] }).unwrap();
    let n = e.call("erase", &json!({"layer": l, "frame": 0, "x": 50, "y": 0, "r": 6})).unwrap();
    assert_eq!(n, json!(1));
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 2);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 1);
    assert_eq!(e.doc.layers[0].cells[0].strokes[0].points.len(), 51);
}

#[test]
fn pick_and_lasso() {
    let mut e = engine();
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 100., 0., 11)), stroke(line(0., 200., 100., 200., 11))] }).unwrap();
    let p = e.call("pick", &json!({"frame": 0, "x": 50, "y": 2})).unwrap();
    assert_eq!(p["stroke"].as_u64().unwrap(), e.doc.layers[0].cells[0].strokes[0].id);
    assert!(e.call("pick", &json!({"frame": 0, "x": 50, "y": 100})).unwrap().is_null());
    let ids = e.call("lasso", &json!({"frame": 0, "layer": l, "poly": [[-10,150],[200,150],[200,250],[-10,250]]})).unwrap();
    assert_eq!(ids.as_array().unwrap().len(), 1);
}

#[test]
fn pose_ik_with_autokey_records_keys_in_one_transaction() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 100., 100., 0., 80.) }).unwrap();
    let a = e.doc.bones[0].id;
    e.exec(Command::AddBone { bone: bone(0, Some(a), 80., 0., 0., 80.) }).unwrap();
    let b = e.doc.bones[1].id;
    let undo_before = e.history.undo.len();
    e.call("begin", &json!({})).unwrap();
    for t in 0..5 {
        e.call("pose", &json!({"frame": 10, "bone": b, "x": 200.0, "y": 120.0 + t as f32 * 5.0, "mode": "ik"})).unwrap();
    }
    e.call("commit", &json!({})).unwrap();
    assert_eq!(e.history.undo.len(), undo_before + 1);
    let w = rig::world(&e.doc, &anim::evaluate(&e.doc, 10.0).locals);
    let tip = w[1].apply(80.0, 0.0);
    assert!(dist2(tip.0, tip.1, 200.0, 140.0).sqrt() < 0.5, "{tip:?}");
    // الإطار 0 بدون مفتاح يأخذ أول مفتاح (ثابت)، والتراجع يمسح كل شيء
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.tracks.is_empty());
}

#[test]
fn render_list_is_well_formed() {
    let mut e = engine();
    let l = first_layer(&e);
    let mut s = stroke(line(0., 0., 100., 50., 20));
    s.fill = Some(0xFFFF8A1E);
    s.closed = true;
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![s] }).unwrap();
    let id = e.add_asset("p.png", "image/png", 4, 4, vec![1, 2, 3]);
    let mut img = Layer::new_draw(0, "صورة");
    img.kind = LayerKind::Image;
    img.cells.clear();
    img.image = Some(ImagePart { asset: id, regions: vec![[0., 0., 4., 4.]], region: 0, x: 10., y: 10., rot: 0., sx: 1., sy: 1., mesh: None });
    e.exec(Command::InsertLayer { index: 1, layer: img }).unwrap();
    let list = render::draw_list(&e.doc, 0.0, None);
    let n = list[0] as usize;
    assert_eq!(n, 5, "طبقة + تعبئة + حافة + طبقة + صورة");
    // نمشي على القائمة للتأكد من الأطوال
    let mut i = 1;
    for _ in 0..n {
        if list[i] == render::ITEM_LAYER {
            i += 4;
        } else if list[i] == render::ITEM_POLY {
            let cnt = list[i + 7] as usize;
            i += 8 + cnt * 2;
        } else {
            i += 9 + 6;
        }
    }
    assert_eq!(i, list.len());
    assert!(list.iter().all(|v| v.is_finite()));
}

#[test]
fn save_load_roundtrip_and_corruption() {
    let mut e = engine();
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 100., 50., 20))] }).unwrap();
    e.add_asset("p.png", "image/png", 2, 2, vec![9; 100]);
    e.exec(Command::AddBone { bone: bone(0, None, 1., 2., 0.3, 10.) }).unwrap();
    let bytes = e.save_bytes().unwrap();
    let (e2, warn) = Engine::from_bytes(&bytes).unwrap();
    assert!(warn.is_empty());
    assert_eq!(e2.doc, e.doc);
    assert_eq!(e2.assets, e.assets);
    // ملف مقطوع لا يسبب انهياراً
    assert!(Engine::from_bytes(&bytes[..bytes.len() / 2]).is_err());
    assert!(Engine::from_bytes(b"not a zip").is_err());
}

#[test]
fn atomic_save_keeps_backup_and_recovers() {
    let dir = std::env::temp_dir().join(format!("risha-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("p.risha");
    let mut e = engine();
    e.save_to(&path).unwrap();
    let l = first_layer(&e);
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(0., 0., 1., 1., 2))] }).unwrap();
    e.save_to(&path).unwrap();
    assert!(path.with_extension("risha.bak").exists());
    // نفسد الأساسي: يفتح من الاحتياطي
    std::fs::write(&path, b"broken").unwrap();
    let (loaded, from_backup) = io::open_with_recovery(&path).unwrap();
    assert!(from_backup);
    assert!(loaded.warnings.iter().any(|w| w.contains("احتياطية")));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn newer_schema_is_refused() {
    let mut e = engine();
    e.doc.schema = SCHEMA_VERSION + 1;
    let bytes = io::encode(&e.doc, &e.assets, "x").unwrap();
    assert!(Engine::from_bytes(&bytes).is_err());
}

#[test]
fn auto_rig_suggests_and_binds() {
    let mut e = engine();
    let l = first_layer(&e);
    // جسم بسيط: رأس + جذع + أطراف
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![
        stroke(line(400., 100., 400., 300., 20)),
        stroke(line(400., 300., 360., 450., 15)),
        stroke(line(400., 300., 440., 450., 15)),
        stroke(line(400., 180., 330., 260., 10)),
        stroke(line(400., 180., 470., 260., 10)),
    ] }).unwrap();
    let r = e.call("auto_rig", &json!({"frame": 0})).unwrap();
    assert!(r["confidence"].as_f64().unwrap() > 0.0);
    assert_eq!(e.doc.bones.len(), 12);
    assert!(e.doc.validate().is_ok());
    assert!(e.doc.layers[0].cells[0].strokes.iter().all(|s| s.skin.is_some()));
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.bones.is_empty());
}

#[test]
fn json_command_bus() {
    let mut e = engine();
    let r = e.call("exec", &json!({"op": "add_layer", "name": "حبر"})).unwrap();
    let id = r["id"].as_u64().unwrap();
    e.call("exec", &json!({"op": "set_layer", "id": id, "opacity": 0.5, "blend": "multiply"})).unwrap();
    assert_eq!(e.doc.layer(id).unwrap().opacity, 0.5);
    assert!(e.call("exec", &json!({"op": "nope"})).is_err());
    let s = e.summary();
    assert_eq!(s["layers"].as_array().unwrap().len(), 2);
    assert_eq!(s["can_undo"], json!(true));
}

#[test]
fn stroke_outline_and_stabilizer() {
    let pts: Vec<(f32, f32, f32)> = (0..10).map(|i| (i as f32 * 10.0, 0.0, 1.0)).collect();
    let poly = risha_core::stroke::outline(Brush::Marker, 10.0, &pts);
    let max_y = poly.iter().map(|p| p.1.abs()).fold(0.0, f32::max);
    assert!((max_y - 5.0).abs() < 0.01);
    let noisy: Vec<Pt> = (0..50).map(|i| Pt { x: i as f32, y: if i % 2 == 0 { 3.0 } else { -3.0 }, p: 1.0 }).collect();
    let st = risha_core::stroke::stabilize(&noisy, 0.7);
    let amp = st[10..40].iter().map(|p| p.y.abs()).fold(0.0, f32::max);
    assert!(amp < 3.0);
    let simp = risha_core::stroke::simplify(&line(0., 0., 100., 0., 101), 0.5);
    assert_eq!(simp.len(), 2);
}

#[test]
fn add_bone_from_screen_points_and_ik_chain() {
    let mut e = engine();
    let r = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 100, "y1": 200})).unwrap();
    let a = r["id"].as_u64().unwrap();
    let r = e.call("add_bone_world", &json!({"parent": a, "x0": 100, "y0": 200, "x1": 180, "y1": 200})).unwrap();
    let b = r["id"].as_u64().unwrap();
    let w = rig::world(&e.doc, &rig::rest_locals(&e.doc));
    let tip = w[1].apply(e.doc.bones[1].length, 0.0);
    assert!(dist2(tip.0, tip.1, 180.0, 200.0) < 1e-3, "{tip:?}");
    e.call("ik_chain", &json!({"bone": b})).unwrap();
    assert_eq!(e.doc.ik_chains[0].bones, vec![a, b]);
    assert!(e.call("add_bone_world", &json!({"x0": 0, "y0": 0, "x1": 1, "y1": 0})).is_err());
    // وضع الراحة يتجاهل المفاتيح
    e.exec(Command::SetKey { target: Target::Bone(a), channel: Channel::Rot, frame: 0.0, value: 0.0, interp: Interp::Linear }).unwrap();
    let rest = render::bones_overlay(&e.doc, -1.0);
    assert!((rest[4] - 100.0).abs() < 1e-3 && (rest[5] - 200.0).abs() < 1e-3);
    assert_eq!(e.call("clear_keys_at", &json!({"frame": 0})).unwrap(), json!(1));
}

#[test]
fn bind_layer_binds_all_strokes() {
    let mut e = engine();
    let l = e.doc.layers[0].id;
    assert!(e.call("bind_layer", &json!({"layer": l})).is_err());
    e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![stroke(line(100.0, 100.0, 100.0, 200.0, 8))] }).unwrap();
    assert!(e.call("bind_layer", &json!({"layer": l})).is_err());
    e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 100, "y1": 200})).unwrap();
    assert_eq!(e.call("bind_layer", &json!({"layer": l})).unwrap(), json!(1));
    assert!(e.doc.layers[0].cells[0].strokes[0].skin.is_some());
}

/// كل أمثلة التطبيق تُفتح بلا تحذيرات، صالحة، وترسم عناصر في كل إطار.
#[test]
fn bundled_examples_are_valid() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut n = 0;
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("risha") { continue; }
        let bytes = std::fs::read(&p).unwrap();
        let io::Loaded { doc, assets, warnings } = io::decode(&bytes).unwrap_or_else(|err| panic!("{}: {err}", p.display()));
        assert!(warnings.is_empty(), "{}: {warnings:?}", p.display());
        doc.validate().unwrap_or_else(|err| panic!("{}: {err}", p.display()));
        assert_eq!(assets.len(), doc.assets.len());
        // بعض الحركات تبدأ أو تنتهي فارغة عن قصد (كعكة تطلع، كوكيز تنوكل)، فالمطلوب يرسم شي بأغلب الإطارات
        let fs = [0, doc.frames / 4, doc.frames / 2, doc.frames * 3 / 4, doc.frames - 1];
        let drawn = fs.iter().filter(|&&f| {
            let list = render::draw_list(&doc, f as f32, None);
            assert!(list.iter().all(|v| v.is_finite()), "{} NaN at frame {f}", p.display());
            list[0] as usize > 0
        }).count();
        assert!(drawn >= 3, "{}: يرسم بـ {drawn} من 5 إطارات", p.display());
        n += 1;
    }
    eprintln!("examples checked: {n}");
}

/// الأطراف الدائرية تبرز للخارج: خط قصير عريض يغطي نصف قطره أمام نقطتي البداية والنهاية.
#[test]
fn round_caps_point_outward() {
    let poly = stroke::outline(Brush::Marker, 30.0, &[(100.0, 100.0, 1.0), (120.0, 100.0, 1.0)]);
    let pts: Vec<(f32, f32)> = poly.clone();
    let max_x = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
    let min_x = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    assert!((max_x - 135.0).abs() < 0.5 && (min_x - 85.0).abs() < 0.5, "{min_x} {max_x}");
    assert!(geom::point_in_polygon(132.0, 100.0, &poly));
    assert!(geom::point_in_polygon(88.0, 100.0, &poly));
}

#[test]
fn cpu_raster_fills_polygons_and_images() {
    use risha_core::{raster, render};
    use std::collections::HashMap;
    // مربع أحمر مملوء 20..60 على لوحة 100×100 بيضاء.
    let mut doc = risha_core::model::Document::new("r", 100, 100, 12, 1);
    doc.background = 0xFFFFFFFF;
    let list = vec![2.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, (0xFFFF0000u32 >> 16) as f32, 0.0, 1.0, 0.0, 4.0, 20.0, 20.0, 60.0, 20.0, 60.0, 60.0, 20.0, 60.0];
    let img = raster::rasterize(&doc, &list, &HashMap::new(), 1.0, true);
    let px = |x: u32, y: u32| { let i = ((y * 100 + x) * 4) as usize; [img.px[i], img.px[i + 1], img.px[i + 2], img.px[i + 3]] };
    assert_eq!(px(40, 40), [255, 0, 0, 255]);
    assert_eq!(px(10, 10), [255, 255, 255, 255]);
    let red: usize = (0..100).flat_map(|y| (0..100).map(move |x| (x, y))).filter(|&(x, y)| px(x, y) == [255, 0, 0, 255]).count();
    assert_eq!(red, 1600);
    // كل مثال مخزون يُرسم بالمعالج بدون انهيار، والإطارات تختلف (الحركة حقيقية).
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map_or(true, |x| x != "risha") { continue; }
        let l = risha_core::io::decode(&std::fs::read(&p).unwrap()).unwrap();
        let assets = raster::decode_assets(&l.assets);
        // ملف موهو الأصلي المحفوظ داخل المشروع مو صورة
        assert_eq!(assets.len(), l.doc.assets.iter().filter(|a| a.mime != risha_core::import::moho_back::MIME).count(), "{p:?} assets decode");
        let a = raster::rasterize(&l.doc, &render::draw_list(&l.doc, 0.0, None), &assets, 0.25, true);
        let still = p.file_name().unwrap().to_string_lossy().starts_with("set_");
        if !still {
            let moved = [4, 3, 2].iter().any(|k| {
                let b = raster::rasterize(&l.doc, &render::draw_list(&l.doc, (l.doc.frames / k) as f32, None), &assets, 0.25, true);
                a.px != b.px
            });
            assert!(moved, "{p:?} frames identical");
        }
        let png = raster::encode_png(&a);
        assert_eq!(raster::decode_png(&png).unwrap().px, a.px);
    }
}

/// القناع: الطبقة تنرسم داخل شكل طبقة ثانية فقط، والمعكوس خارجه، وحذف القناع يرجع بالتراجع.
#[test]
fn layer_clip_masks_in_engine_and_raster() {
    use risha_core::{raster, render};
    use std::collections::HashMap;
    let mut e = Engine::new(Document::new("m", 100, 100, 12, 4));
    let x = |e: &mut Engine, v: serde_json::Value| e.exec(serde_json::from_value(v).unwrap());
    let sq = |x0: f32, y0: f32, x1: f32, y1: f32, c: u32| json!({"id":0,"color":c,"width":0.0,"brush":"ink","opacity":1.0,"fill":c,"closed":true,
        "points":[{"x":x0,"y":y0,"p":1.0},{"x":x1,"y":y0,"p":1.0},{"x":x1,"y":y1,"p":1.0},{"x":x0,"y":y1,"p":1.0}]});
    let red = x(&mut e, json!({"op":"add_layer","name":"red"})).unwrap()["id"].as_u64().unwrap();
    x(&mut e, json!({"op":"add_strokes","layer":red,"frame":0,"strokes":[sq(0.0,0.0,100.0,100.0,0xFFFF0000u32)]})).unwrap();
    let m = x(&mut e, json!({"op":"add_layer","name":"mask"})).unwrap()["id"].as_u64().unwrap();
    x(&mut e, json!({"op":"add_strokes","layer":m,"frame":0,"strokes":[sq(20.0,20.0,60.0,60.0,0xFF000000u32)]})).unwrap();
    x(&mut e, json!({"op":"set_layer","id":m,"visible":false})).unwrap();
    x(&mut e, json!({"op":"set_layer","id":red,"clip":m})).unwrap();
    let px = |e: &Engine| {
        let img = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &HashMap::new(), 1.0, true);
        move |x: usize, y: usize| { let i = (y * 100 + x) * 4; [img.px[i], img.px[i + 1], img.px[i + 2]] }
    };
    let p = px(&e);
    assert_eq!(p(40, 40), [255, 0, 0], "داخل القناع أحمر");
    assert_ne!(p(80, 80), [255, 0, 0], "برا القناع ما ينرسم");
    x(&mut e, json!({"op":"set_layer","id":red,"clip_invert":true})).unwrap();
    let p = px(&e);
    assert_ne!(p(40, 40), [255, 0, 0]);
    assert_eq!(p(80, 80), [255, 0, 0], "المعكوس: برا القناع أحمر");
    // حذف طبقة القناع يفك القناع، والتراجع يرجعه
    x(&mut e, json!({"op":"remove_layer","id":m})).unwrap();
    assert_eq!(e.doc.layer(red).unwrap().clip, None);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layer(red).unwrap().clip, Some(m));
    e.doc.validate().unwrap();
    // قناع لنفس الطبقة مرفوض
    assert!(x(&mut e, json!({"op":"set_layer","id":red,"clip":red})).is_err());
}

/// صورة من المعرض تصير طبقة صورة بنص اللوحة، تتصدّر وتترسم، وتراجع وحدة تشيلها.
#[test]
fn gallery_image_becomes_layer_and_undoes() {
    let mut e = risha_core::Engine::new(risha_core::model::Document::new("t", 400, 300, 24, 24));
    let png = risha_core::raster::encode_png(&risha_core::raster::Rgba { w: 800, h: 400, px: [10u8, 200, 30, 255].iter().copied().cycle().take(800 * 400 * 4).collect() });
    let asset = e.add_asset("photo", "image/png", 800, 400, png);
    let n0 = e.doc.layers.len();
    let r = e.call("add_image_layer", &serde_json::json!({"asset": asset})).unwrap();
    assert_eq!(e.doc.layers.len(), n0 + 1);
    let l = e.doc.layers.last().unwrap();
    assert_eq!(l.id, r["id"].as_u64().unwrap());
    let img = l.image.as_ref().unwrap();
    assert!((img.sx - 0.45).abs() < 1e-3, "scale {}", img.sx); // 400*0.9/800
    assert_eq!((img.x, img.y), (200.0, 150.0));
    let dl = risha_core::render::draw_list(&e.doc, 0.0, None);
    assert!(dl[0] >= 2.0);
    e.call("undo", &serde_json::json!({})).unwrap();
    assert_eq!(e.doc.layers.len(), n0);
}

/// الصوت: مقطع يتحفظ داخل ملف المشروع ويرجع بنفس الإعدادات، والتراجع يشيله.
#[test]
fn audio_clips_saved_inside_project_and_undoable() {
    let mut e = Engine::new(Document::new("s", 200, 200, 24, 48));
    let wav = b"RIFF....WAVEfmt fake-audio-bytes".to_vec();
    let a = e.add_asset("beat.wav", "audio/wav", 1, 1, wav.clone());
    let id = e.call("add_audio", &json!({"asset": a, "name": "إيقاع", "start": 12})).unwrap();
    assert!(id.as_u64().unwrap() > 0);
    let mut clips = e.doc.audio.clone();
    clips[0].volume = 0.5;
    clips[0].trim = 1.25;
    e.call("set_audio", &json!({"clips": clips})).unwrap();
    let bytes = io::encode(&e.doc, &e.assets, "t").unwrap();
    let l = io::decode(&bytes).unwrap();
    assert_eq!(l.doc.audio.len(), 1);
    let c = &l.doc.audio[0];
    assert_eq!((c.name.as_str(), c.start, c.volume, c.trim), ("إيقاع", 12.0, 0.5, 1.25));
    assert_eq!(l.assets.get(&c.asset).unwrap(), &wav);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.audio[0].volume, 1.0);
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.audio.is_empty());
    assert!(e.call("add_audio", &json!({"asset": 999999})).is_err());
}

fn line_stroke(pts: &[(f32, f32)], closed: bool) -> Stroke {
    Stroke { id: 0, color: 0xFF000000, width: 4.0, brush: Brush::Pen, opacity: 1.0, points: pts.iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect(), fill: None, closed, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

/// أدوات الخطوط: الكيّ ينعّم، المغناطيس يسحب، التثخين يغيّر الضغط، القص يقسم، وكلها تتراجع.
#[test]
fn stroke_tools_smooth_magnet_thicken_cut() {
    let mut e = Engine::new(Document::new("t", 400, 400, 24, 24));
    let layer = e.doc.layers[0].id;
    let zig: Vec<(f32, f32)> = (0..21).map(|i| (100.0 + i as f32 * 10.0, 200.0 + if i % 2 == 0 { 8.0 } else { -8.0 })).collect();
    e.exec(Command::AddStrokes { layer, frame: 0, strokes: vec![line_stroke(&zig, false)] }).unwrap();
    let rough = |e: &Engine| { let p = &e.doc.layers[0].cells[0].strokes[0].points; p.windows(2).map(|w| (w[1].y - w[0].y).abs()).sum::<f32>() };
    let r0 = rough(&e);
    for _ in 0..5 { e.call("sculpt", &json!({"layer": layer, "frame": 0, "x": 200, "y": 200, "r": 80, "mode": "smooth", "strength": 1.0})).unwrap(); }
    assert!(rough(&e) < r0 * 0.5, "الكيّ لازم ينعّم: {} -> {}", r0, rough(&e));
    let before = e.doc.layers[0].cells[0].strokes[0].points[10];
    e.call("sculpt", &json!({"layer": layer, "frame": 0, "x": before.x, "y": before.y, "r": 30, "mode": "magnet", "dx": 0, "dy": 40})).unwrap();
    let after = e.doc.layers[0].cells[0].strokes[0].points[10];
    assert!((after.y - before.y - 40.0).abs() < 0.5);
    assert_eq!(e.doc.layers[0].cells[0].strokes[0].points[0].y, 208.0, "النقاط البعيدة ما تتحرك");
    e.call("sculpt", &json!({"layer": layer, "frame": 0, "x": 300, "y": 200, "r": 15, "mode": "thin", "strength": 1.0})).unwrap();
    assert!(e.doc.layers[0].cells[0].strokes[0].points[20].p < 1.0);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells[0].strokes[0].points[20].p, 1.0);
    let n = e.call("cut_stroke", &json!({"layer": layer, "frame": 0, "x": 205, "y": after.y, "tol": 20})).unwrap();
    assert_eq!(n, json!(2));
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 2);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 1);
    assert!(e.call("cut_stroke", &json!({"layer": layer, "frame": 0, "x": 10, "y": 10, "tol": 5})).is_err());
}

/// التعبئة الذكية: دائرة بيها فتحة 6 بكسل تتعبّى ويا سد الفجوات، وبدونه ترفض لأن المنطقة مفتوحة.
#[test]
fn bucket_fill_closes_small_gaps_and_goes_under_lines() {
    let mut e = Engine::new(Document::new("t", 400, 400, 24, 24));
    let layer = e.doc.layers[0].id;
    let ring: Vec<(f32, f32)> = (0..=59).map(|i| { let t = i as f32 / 60.0 * std::f32::consts::TAU; (200.0 + 100.0 * t.cos(), 200.0 + 100.0 * t.sin()) }).collect();
    e.exec(Command::AddStrokes { layer, frame: 0, strokes: vec![line_stroke(&ring, false)] }).unwrap();
    let open = e.call("bucket_fill", &json!({"layer": layer, "frame": 0, "x": 200, "y": 200, "gap": 0, "color": 0xFFFF0000u32}));
    assert!(open.is_err(), "بدون سد الفجوات لازم ترفض");
    let r = e.call("bucket_fill", &json!({"layer": layer, "frame": 0, "x": 200, "y": 200, "gap": 16, "color": 0xFFFF0000u32})).unwrap();
    let cell = &e.doc.layers[0].cells[0];
    assert_eq!(cell.strokes.len(), 2);
    assert_eq!(cell.strokes[0].id, r["id"].as_u64().unwrap(), "التعبئة تنحط تحت الخط");
    let poly: Vec<(f32, f32)> = cell.strokes[0].points.iter().map(|p| (p.x, p.y)).collect();
    assert!(geom::point_in_polygon(200.0, 200.0, &poly));
    assert!(geom::point_in_polygon(200.0 + 97.0, 200.0, &poly), "التعبئة توصل للخط");
    assert!(!geom::point_in_polygon(200.0 + 115.0, 200.0, &poly), "ما تطلع برّه الخط");
    assert!(e.call("bucket_fill", &json!({"layer": layer, "frame": 0, "x": 300, "y": 200, "gap": 16, "color": 1})).is_err(), "فوق الخط ترفض");
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 1);
}

/// التنعيمات الجديدة: تبدي من 0 وتنتهي بـ1، والتجاوز يعبر الهدف، والارتداد يرجع، وتنغيّر بأمر واحد مع تراجع.
#[test]
fn back_bounce_elastic_easings_and_set_interp() {
    for i in [Interp::Back { s: 1.70158 }, Interp::BackInOut { s: 1.70158 }, Interp::Bounce, Interp::Elastic] {
        assert!(shape(i, 0.0).abs() < 1e-4, "{i:?} يبدي من 0");
        assert!((shape(i, 1.0) - 1.0).abs() < 1e-4, "{i:?} ينتهي بـ1");
    }
    assert!((0..100).any(|k| shape(Interp::Back { s: 1.70158 }, k as f32 / 100.0) > 1.05), "Back يتجاوز");
    assert!((0..100).any(|k| shape(Interp::Elastic, k as f32 / 100.0) > 1.1), "Elastic يهتز");
    let b: Vec<f32> = (0..=100).map(|k| shape(Interp::Bounce, k as f32 / 100.0)).collect();
    assert!(b.windows(2).any(|w| w[1] < w[0]), "Bounce يرجع لتحت (نطّة)");
    assert!(b.iter().all(|v| *v <= 1.0 + 1e-4), "Bounce ما يعبر الهدف");

    let mut e = Engine::new(Document::new("t", 200, 200, 24, 48));
    let bone = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 150, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    e.exec(Command::SetKey { target: Target::Bone(bone), channel: Channel::Y, frame: 0.0, value: 0.0, interp: Interp::Linear }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(bone), channel: Channel::Y, frame: 20.0, value: 100.0, interp: Interp::Linear }).unwrap();
    let n = e.call("set_interp_at", &json!({"frame": 0, "interp": {"kind": "bounce"}})).unwrap();
    assert_eq!(n, json!(1));
    let y = |e: &Engine, f: f32| { let l = anim::evaluate(&e.doc, f).locals; l[e.doc.bone_index(bone).unwrap()].y };
    let mid = y(&e, 7.0);
    assert!((mid - 100.0 * shape(Interp::Bounce, 7.0 / 20.0)).abs() < 0.5, "{mid}");
    e.call("undo", &json!({})).unwrap();
    assert!((y(&e, 7.0) - 35.0).abs() < 0.5);
}

/// الرسومات الوسيطة: خط بالإطار 0 وخط مقلوب الاتجاه بالإطار 10 يطلع بينهم 9 رسومات بنص الطريق، والتراجع يمسحهن.
#[test]
fn inbetween_drawings_between_two_keys() {
    let mut e = Engine::new(Document::new("t", 400, 400, 24, 24));
    let layer = e.doc.layers[0].id;
    e.exec(Command::AddStrokes { layer, frame: 0, strokes: vec![line_stroke(&[(0.0, 0.0), (100.0, 0.0)], false)] }).unwrap();
    e.exec(Command::AddCell { layer, frame: 10, copy: false }).unwrap();
    e.exec(Command::AddStrokes { layer, frame: 10, strokes: vec![line_stroke(&[(100.0, 200.0), (50.0, 200.0), (0.0, 200.0)], false)] }).unwrap();
    let n = e.call("inbetween", &json!({"layer": layer, "from": 0, "to": 10})).unwrap();
    assert_eq!(n, json!(9));
    let l = &e.doc.layers[0];
    assert_eq!(l.cells.len(), 11);
    let mid = &l.cells.iter().find(|c| c.frame == 5).unwrap().strokes[0];
    assert!((mid.points[0].x - 0.0).abs() < 1.0 && (mid.points[0].y - 100.0).abs() < 1.0, "البداية تطابق البداية رغم القلب: {:?}", mid.points[0]);
    assert!((mid.points.last().unwrap().x - 100.0).abs() < 1.0);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells.len(), 2);
    assert!(e.call("inbetween", &json!({"layer": layer, "from": 0, "to": 1})).is_err());
}

/// مزامنة الفم: الصوت العالي يفتح الفم (sy يكبر)، والصمت يسكّره، والتراجع يرجّع.
#[test]
fn lipsync_opens_mouth_with_loudness() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 48));
    let b = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 120, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    let amps: Vec<f32> = (0..24).map(|i| if (6..12).contains(&i) { 1.0 } else { 0.0 }).collect();
    e.call("lipsync", &json!({"bone": b, "amps": amps, "start": 0})).unwrap();
    let sy = |e: &Engine, f: f32| anim::evaluate(&e.doc, f).locals[e.doc.bone_index(b).unwrap()].sy;
    assert!((sy(&e, 2.0) - 1.0).abs() < 0.05, "صمت = فم مسكّر");
    assert!(sy(&e, 10.0) > 1.8, "صوت عالي = فم مفتوح: {}", sy(&e, 10.0));
    assert!((sy(&e, 20.0) - 1.0).abs() < 0.1);
    e.call("undo", &json!({})).unwrap();
    assert!((sy(&e, 10.0) - 1.0).abs() < 1e-4);
}

/// مؤثرات الطبقة: الظل يطلع بالمكان المزاح، والضبط يغيّر اللون، والتراجع يشيلها.
#[test]
fn layer_effects_shadow_glow_adjust() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 1));
    let sq = json!({"id":0,"color":0xFFFF0000u32,"width":1,"brush":"marker","opacity":1,"closed":true,"fill":0xFFFF0000u32,
        "points":[{"x":30,"y":30,"p":1},{"x":50,"y":30,"p":1},{"x":50,"y":50,"p":1},{"x":30,"y":50,"p":1}]});
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![serde_json::from_value(sq).unwrap()] }).unwrap();
    let px = |e: &Engine, x: usize, y: usize| { let im = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false); let k = (y * 100 + x) * 4; [im.px[k], im.px[k+1], im.px[k+2], im.px[k+3]] };
    assert_eq!(px(&e, 65, 65)[3], 0);
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"shadow","dx":25,"dy":25,"blur":1,"color":0xFF000000u32}]})).unwrap();
    let s = px(&e, 65, 65); assert!(s[3] > 200 && s[0] < 30, "الظل لازم يطلع: {s:?}");
    assert!(px(&e, 40, 40)[0] > 240, "الرسمة فوق الظل");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"adjust","hue":120}]})).unwrap();
    let h = px(&e, 40, 40); assert!(h[1] > h[0], "دوران اللون يخلي الأحمر أخضر: {h:?}");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"glow","radius":6,"color":0xFFFFFF00u32}]})).unwrap();
    assert!(px(&e, 53, 40)[3] > 20, "التوهج حول الرسمة");
    e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap();
    assert_eq!(px(&e, 65, 65)[3], 0);
}

/// مكتبة الوضعيات والحركات: نحفظ وضعية ونطبقها بإطار ثاني، ونحفظ حركة ونكررها.
#[test]
fn pose_and_action_library() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 100));
    let b = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 140, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    let key = |e: &mut Engine, f: f32, v: f32| e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: f, value: v, interp: Interp::Linear }).unwrap();
    key(&mut e, 0.0, 0.0); key(&mut e, 5.0, 1.0); key(&mut e, 10.0, 0.0);
    let rot = |e: &Engine, f: f32| anim::evaluate_keys(&e.doc, f).locals[e.doc.bone_index(b).unwrap()].rot;
    assert_eq!(e.call("save_pose", &json!({"name": "رفع", "frame": 5})).unwrap(), json!(0));
    e.call("apply_pose", &json!({"index": 0, "frame": 40})).unwrap();
    assert!((rot(&e, 40.0) - 1.0).abs() < 1e-4);
    e.call("save_action", &json!({"name": "هزة", "from": 0, "to": 10})).unwrap();
    e.call("apply_action", &json!({"index": 0, "frame": 60, "repeat": 3})).unwrap();
    assert!((rot(&e, 65.0) - 1.0).abs() < 1e-4 && (rot(&e, 75.0) - 1.0).abs() < 1e-4 && (rot(&e, 85.0) - 1.0).abs() < 1e-4);
    assert!(e.call("apply_action", &json!({"index": 0, "frame": 95, "repeat": 2})).is_err(), "برا المشهد");
    let keys = |e: &Engine| e.doc.tracks.iter().find(|t| t.channel == Channel::Rot).unwrap().keys.len();
    assert_eq!(keys(&e), 4 + 7, "الحدود المشتركة بين التكرارات مفتاح واحد");
    e.call("undo", &json!({})).unwrap();
    assert_eq!(keys(&e), 4);
    let lib = e.call("library", &json!({"kind": "action"})).unwrap();
    assert_eq!(lib[0]["name"], "هزة");
}

/// قيود جديدة: التمطط للهدف ونسخ المكان.
#[test]
fn stretch_to_and_copy_location_constraints() {
    let mut e = Engine::new(Document::new("t", 400, 400, 24, 10));
    let arm = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 150, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    let tgt = e.call("add_bone_world", &json!({"x0": 100, "y0": 250, "x1": 120, "y1": 250})).unwrap()["id"].as_u64().unwrap();
    let fx1: fx::Fx = serde_json::from_value(json!({"type": "stretch_to", "bone": arm, "target": tgt})).unwrap();
    e.exec(Command::ReplaceFx { fx: vec![fx1.clone()], camera: None }).unwrap();
    let w = |e: &Engine, b: u64| { let ctx = render::frame_ctx(&e.doc, 0.0); let i = e.doc.bone_index(b).unwrap(); let m = ctx.world[i]; (m.apply(0.0, 0.0), m.apply(e.doc.bones[i].length, 0.0)) };
    let (_, tip) = w(&e, arm);
    assert!((tip.0 - 100.0).abs() < 0.5 && (tip.1 - 250.0).abs() < 0.5, "رأس الذراع لازم يوصل للهدف: {tip:?}");
    let f = e.call("add_bone_world", &json!({"x0": 300, "y0": 300, "x1": 320, "y1": 300})).unwrap()["id"].as_u64().unwrap();
    let fx2: fx::Fx = serde_json::from_value(json!({"type": "copy_loc", "bone": f, "source": tgt, "dx": 0, "dy": -10})).unwrap();
    e.exec(Command::ReplaceFx { fx: vec![fx1, fx2], camera: None }).unwrap();
    let (o, _) = w(&e, f);
    assert!((o.0 - 100.0).abs() < 0.5 && (o.1 - 240.0).abs() < 0.5, "لازم يلحق الهدف: {o:?}");
}

/// تكرار الحركة: بعد آخر مفتاح الحركة تعيد من أولها، والتراجع يوقفها، وتنحفظ بالملف.
#[test]
fn cycle_repeats_motion_after_last_key() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 100));
    let b = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 140, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    for (f, v) in [(0.0, 0.0), (5.0, 1.0), (10.0, 0.0)] {
        e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: f, value: v, interp: Interp::Linear }).unwrap();
    }
    let rot = |e: &Engine, f: f32| anim::evaluate_keys(&e.doc, f).locals[e.doc.bone_index(b).unwrap()].rot;
    assert!(rot(&e, 25.0).abs() < 1e-4, "بدون تكرار يبقى على آخر قيمة");
    e.exec(Command::SetCycle { target: Target::Bone(b), on: true }).unwrap();
    assert!((rot(&e, 25.0) - 1.0).abs() < 1e-4 && (rot(&e, 95.0) - 1.0).abs() < 1e-4);
    let saved: Document = serde_json::from_str(&serde_json::to_string(&e.doc).unwrap()).unwrap();
    assert_eq!(saved.cycles.len(), 1);
    e.call("undo", &json!({})).unwrap();
    assert!(rot(&e, 25.0).abs() < 1e-4);
}

/// ورقة التعريض: تطويل وتقصير مدة الرسمة بإزاحة الرسمات الي بعدها.
#[test]
fn xsheet_shift_cells_hold_longer_and_shorter() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 20));
    e.exec(Command::AddCell { layer: 1, frame: 4, copy: false }).unwrap();
    e.exec(Command::AddCell { layer: 1, frame: 8, copy: false }).unwrap();
    let frames = |e: &Engine| e.doc.layer(1).unwrap().cells.iter().map(|c| c.frame).collect::<Vec<_>>();
    e.call("shift_cells", &json!({"layer": 1, "from": 4, "by": 2})).unwrap();
    assert_eq!(frames(&e), vec![0, 6, 10]);
    e.call("shift_cells", &json!({"layer": 1, "from": 6, "by": -3})).unwrap();
    assert_eq!(frames(&e), vec![0, 3, 7]);
    assert!(e.call("shift_cells", &json!({"layer": 1, "from": 3, "by": -3})).is_err());
    assert!(e.call("shift_cells", &json!({"layer": 1, "from": 7, "by": 13})).is_err());
    e.call("undo", &json!({})).unwrap();
    assert_eq!(frames(&e), vec![0, 6, 10]);
}

/// علامات الخط الزمني تنحفظ بالملف وتنشال بنص فاضي.
#[test]
fn timeline_markers() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 30));
    e.call("set_marker", &json!({"frame": 12, "text": "يضحك هنا"})).unwrap();
    assert_eq!(e.call("markers", &json!({})).unwrap()["12"], "يضحك هنا");
    let d: Document = serde_json::from_str(&serde_json::to_string(&e.doc).unwrap()).unwrap();
    let mut e2 = Engine::new(d);
    assert_eq!(e2.call("markers", &json!({})).unwrap()["12"], "يضحك هنا");
    e.call("set_marker", &json!({"frame": 12, "text": ""})).unwrap();
    assert!(e.call("markers", &json!({})).unwrap().as_object().unwrap().is_empty());
    assert!(e.call("set_marker", &json!({"frame": 40, "text": "x"})).is_err());
}

/// ضبابية الحركة تمد الرسمة باتجاهها، والبكسلة تخلي مربعات بلون واحد.
#[test]
fn motion_blur_and_pixelate_effects() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 1));
    let sq = json!({"id":0,"color":0xFFFF0000u32,"width":1,"brush":"marker","opacity":1,"closed":true,"fill":0xFFFF0000u32,
        "points":[{"x":40,"y":40,"p":1},{"x":60,"y":40,"p":1},{"x":60,"y":60,"p":1},{"x":40,"y":60,"p":1}]});
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![serde_json::from_value(sq).unwrap()] }).unwrap();
    let img = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false);
    let a = |im: &raster::Rgba, x: usize, y: usize| im.px[(y * 100 + x) * 4 + 3];
    assert_eq!(a(&img(&e), 66, 50), 0);
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"motion_blur","angle":0,"length":20}]})).unwrap();
    let m = img(&e); assert!(a(&m, 66, 50) > 30 && a(&m, 50, 30) < 5, "تمتد أفقياً بس");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"pixelate","size":16}]})).unwrap();
    let p = img(&e); let k = |x: usize, y: usize| p.px[(y * 100 + x) * 4 + 3];
    assert_eq!(k(48, 48), k(63, 63)); assert_eq!(k(33, 33), k(46, 46)); assert_ne!(k(47, 47), k(48, 48));
}

/// المشغّل: دوران عظمة يمطّ عظمة ثانية.
#[test]
fn driver_rotation_drives_scale() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 10));
    let a = e.call("add_bone_world", &json!({"x0": 50, "y0": 50, "x1": 90, "y1": 50})).unwrap()["id"].as_u64().unwrap();
    let b = e.call("add_bone_world", &json!({"x0": 120, "y0": 50, "x1": 160, "y1": 50})).unwrap()["id"].as_u64().unwrap();
    let d: fx::Fx = serde_json::from_value(json!({"type":"driver","bone": b,"channel":"sy","source": a,"source_channel":"rot","factor":0.5})).unwrap();
    e.exec(Command::ReplaceFx { fx: vec![d], camera: None }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(a), channel: Channel::Rot, frame: 5.0, value: 1.0, interp: Interp::Linear }).unwrap();
    let sy = anim::evaluate(&e.doc, 5.0).locals[e.doc.bone_index(b).unwrap()].sy;
    assert!((sy - 1.5).abs() < 1e-3, "{sy}");
}

/// المنحنى بمقبضين: (0,0,1,1) خطي، ومقابض للبداية البطيئة تخلي النص أقل من الخطي، وممكن يتجاوز.
#[test]
fn bezier_curve_interp() {
    use risha_core::anim::{cubic_bezier, shape};
    for t in [0.1f32, 0.5, 0.9] { assert!((cubic_bezier(t, 0.0, 0.0, 1.0, 1.0) - t).abs() < 1e-3); }
    assert!(cubic_bezier(0.5, 0.42, 0.0, 1.0, 1.0) < 0.35);
    assert!((cubic_bezier(0.5, 0.42, 0.0, 0.58, 1.0) - 0.5).abs() < 1e-3);
    let over = (0..=20).map(|i| shape(Interp::Bezier { x1: 0.3, y1: 1.6, x2: 0.6, y2: 1.0 }, i as f32 / 20.0)).fold(0.0f32, f32::max);
    assert!(over > 1.05, "{over}");
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 20));
    let b = e.call("add_bone_world", &json!({"x0": 10, "y0": 10, "x1": 40, "y1": 10})).unwrap()["id"].as_u64().unwrap();
    e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: 0.0, value: 0.0, interp: Interp::Linear }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: 10.0, value: 1.0, interp: Interp::Linear }).unwrap();
    e.call("set_interp_at", &json!({"frame": 0, "bone": b, "interp": {"kind":"bezier","x1":0.9,"y1":0.0,"x2":1.0,"y2":0.1}})).unwrap();
    let r = anim::evaluate(&e.doc, 5.0).locals[e.doc.bone_index(b).unwrap()].rot;
    assert!(r < 0.1, "بداية بطيئة: {r}");
    assert!(e.save_bytes().is_ok());
}

/// الموجة تزيح الحواف، والضجيج يغيّر الألوان، وحذف اللون يشيل الأخضر ويخلي الأحمر.
#[test]
fn wave_noise_chroma_effects() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 4));
    let rect = |x0: f32, col: u32| serde_json::from_value::<risha_core::model::Stroke>(json!({"id":0,"color":col,"width":1,"brush":"marker","opacity":1,"closed":true,"fill":col,
        "points":[{"x":x0,"y":10,"p":1},{"x":x0+40.0,"y":10,"p":1},{"x":x0+40.0,"y":90,"p":1},{"x":x0,"y":90,"p":1}]})).unwrap();
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![rect(5.0, 0xFF00FF00), rect(55.0, 0xFFFF0000)] }).unwrap();
    let img = |e: &Engine, f: f32| raster::rasterize(&e.doc, &render::draw_list(&e.doc, f, None), &Default::default(), 1.0, false);
    let px = |im: &raster::Rgba, x: usize, y: usize| { let i = (y * 100 + x) * 4; [im.px[i], im.px[i + 1], im.px[i + 2], im.px[i + 3]] };
    let base = img(&e, 0.0);
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"chroma_key","color":0xFF00FF00u32,"tolerance":0.2}]})).unwrap();
    let k = img(&e, 0.0);
    assert_eq!(px(&k, 25, 50)[3], 0, "الأخضر انشال");
    assert_eq!(px(&k, 75, 50), px(&base, 75, 50), "الأحمر باقي");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"wave","amplitude":6,"wavelength":20}]})).unwrap();
    let w = img(&e, 0.0);
    let edges: Vec<usize> = (10..90).map(|y| (0..100).find(|&x| px(&w, x, y)[3] > 128).unwrap_or(0)).collect();
    assert!(edges.iter().max().unwrap() - edges.iter().min().unwrap() >= 8, "الحافة تتموج {edges:?}");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"noise","amount":0.3}]})).unwrap();
    let (n0, n1) = (img(&e, 0.0), img(&e, 1.0));
    let diff = (20..40).filter(|&x| px(&n0, x, 50) != px(&base, x, 50)).count();
    assert!(diff > 10, "ضجيج {diff}");
    assert_ne!(px(&n0, 30, 50), px(&n1, 30, 50), "يتغير كل إطار");
    assert_eq!(px(&n0, 50, 50)[3], 0, "ما يضيف ضجيج للفراغ");
}

/// التدرّج: الخطي يتغير من لون للون على عرض الشكل، والدائري من النص للأطراف، ويرجع بالتراجع.
#[test]
fn gradient_fill_linear_and_radial() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 1));
    let sq: Stroke = serde_json::from_value(json!({"id":0,"color":0,"width":0,"brush":"marker","opacity":1,"closed":true,"fill":0xFFFF0000u32,
        "points":[{"x":10,"y":10,"p":1},{"x":90,"y":10,"p":1},{"x":90,"y":90,"p":1},{"x":10,"y":90,"p":1}]})).unwrap();
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sq] }).unwrap();
    let img = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false);
    let px = |im: &raster::Rgba, x: usize, y: usize| { let i = (y * 100 + x) * 4; [im.px[i], im.px[i + 1], im.px[i + 2], im.px[i + 3]] };
    assert_eq!(e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"color2":0xFF0000FFu32,"angle":0}})).unwrap(), json!(1));
    let g = img(&e);
    let (l, m, r) = (px(&g, 12, 50), px(&g, 50, 50), px(&g, 88, 50));
    assert!(l[0] > 220 && l[2] < 35, "يسار أحمر {l:?}");
    assert!(r[2] > 220 && r[0] < 35, "يمين أزرق {r:?}");
    assert!(m[0] > 90 && m[2] > 90, "النص خليط {m:?}");
    assert_eq!(px(&g, 50, 12), px(&g, 50, 88), "خطي أفقي: فوق وجوه نفس اللون");
    e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"radial":true,"color2":0xFF0000FFu32}})).unwrap();
    let rd = img(&e);
    assert!(px(&rd, 50, 50)[0] > 240 && px(&rd, 12, 12)[2] > 150);
    e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap();
    assert_eq!(px(&img(&e), 88, 50)[0], 255, "رجع أحمر بالتراجع");
}

/// شبكة التشويه: ذراع (صورة 80×20) بعظمتين؛ لفّة الكوع تثني الصورة، والصلابة تخلي الجزء المصلّب يدور كتلة وحدة.
#[test]
fn image_mesh_bends_with_bones_and_rigidity() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 10));
    let (w, h) = (80u32, 20u32);
    let px: Vec<u8> = (0..w * h).flat_map(|_| [200u8, 60, 40, 255]).collect();
    let png = raster::encode_png(&raster::Rgba { w, h, px });
    let asset = e.add_asset("arm.png", "image/png", w, h, png);
    let mut img = Layer::new_draw(0, "ذراع");
    img.kind = LayerKind::Image; img.cells.clear();
    img.image = Some(ImagePart { asset, regions: vec![[0., 0., w as f32, h as f32]], region: 0, x: 100., y: 100., rot: 0., sx: 1., sy: 1., mesh: None });
    e.exec(Command::InsertLayer { index: 1, layer: img }).unwrap();
    let lid = e.doc.layers[1].id;
    let up = e.call("add_bone_world", &json!({"x0": 60, "y0": 100, "x1": 100, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    let lo = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 140, "y1": 100, "parent": up})).unwrap()["id"].as_u64().unwrap();
    let r = e.call("mesh_bind", &json!({"layer": lid, "cols": 10, "rows": 2})).unwrap();
    assert_eq!(r["points"], json!(33));
    let assets = raster::decode_assets(&e.assets);
    let img_at = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &assets, 1.0, false);
    let a = |im: &raster::Rgba, x: usize, y: usize| im.px[(y * 200 + x) * 4 + 3];
    let straight = img_at(&e);
    assert!(a(&straight, 130, 100) > 200 && a(&straight, 130, 130) == 0, "مستقيمة");
    e.exec(Command::SetKey { target: Target::Bone(lo), channel: Channel::Rot, frame: 0.0, value: std::f32::consts::FRAC_PI_2, interp: Interp::Linear }).unwrap();
    let bent = img_at(&e);
    if let Ok(dir) = std::env::var("MESH_PNG") {
        std::fs::write(format!("{dir}/mesh-straight.png"), raster::encode_png(&straight)).unwrap();
        std::fs::write(format!("{dir}/mesh-bent.png"), raster::encode_png(&bent)).unwrap();
    }
    assert!(a(&bent, 100, 128) > 200, "الساعد نزل لجوه");
    assert!(a(&bent, 135, 100) < 50, "ما بقى شي مستقيم");
    assert!(a(&bent, 75, 100) > 200, "العضد بمكانه");
    e.call("mesh_rigid", &json!({"layer": lid, "x": 125, "y": 100, "r": 30, "amount": 1})).unwrap();
    let mesh = e.doc.layer(lid).unwrap().image.as_ref().unwrap().mesh.clone().unwrap();
    assert!(mesh.rigid.iter().filter(|&&v| v > 0.5).count() >= 3);
    e.call("mesh_clear", &json!({"layer": lid})).unwrap();
    assert!(e.doc.layer(lid).unwrap().image.as_ref().unwrap().mesh.is_none());
}

/// طبقات الحركة: حركة محفوظة تنحط شريط بإطار 10 وتتكرر مرتين، والمفاتيح الأصلية ما تتغير؛ والإضافية تنجمع فوق؛ والكتم يطفيها.
#[test]
fn nla_strips_place_repeat_blend() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 60));
    let b = e.call("add_bone_world", &json!({"x0": 50, "y0": 50, "x1": 90, "y1": 50})).unwrap()["id"].as_u64().unwrap();
    for (fr, v) in [(0.0, 0.0), (4.0, 1.0)] {
        e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: fr, value: v, interp: Interp::Linear }).unwrap();
    }
    e.call("save_action", &json!({"name": "لفّة", "from": 0, "to": 4})).unwrap();
    e.doc.tracks.clear();
    let rot = |e: &Engine, f: f32| anim::evaluate(&e.doc, f).locals[e.doc.bone_index(b).unwrap()].rot;
    let id = e.call("add_strip", &json!({"index": 0, "start": 10, "repeat": 2})).unwrap()["id"].as_u64().unwrap();
    assert!(e.doc.tracks.is_empty(), "ما يكتب مفاتيح");
    assert!(rot(&e, 5.0).abs() < 1e-4, "قبل الشريط وضع الراحة");
    assert!((rot(&e, 12.0) - 0.5).abs() < 1e-3);
    assert!((rot(&e, 16.0) - 0.5).abs() < 1e-3, "التكرار الثاني");
    assert!(rot(&e, 30.0).abs() < 1e-4, "بعد الشريط يرجع");
    e.call("update_strip", &json!({"id": id, "influence": 0.5})).unwrap();
    assert!((rot(&e, 12.0) - 0.25).abs() < 1e-3, "نص التأثير");
    e.call("update_strip", &json!({"id": id, "influence": 1.0, "additive": true})).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(b), channel: Channel::Rot, frame: 0.0, value: 0.3, interp: Interp::Linear }).unwrap();
    assert!((rot(&e, 12.0) - 0.8).abs() < 1e-3, "إضافي فوق المفتاح {}", rot(&e, 12.0));
    e.call("update_strip", &json!({"id": id, "muted": true})).unwrap();
    assert!((rot(&e, 12.0) - 0.3).abs() < 1e-3, "مكتوم");
    e.call("remove_strip", &json!({"id": id})).unwrap();
    assert!(e.doc.strips.is_empty());
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.strips.len(), 1, "يرجع بالتراجع");
    let bytes = e.save_bytes().unwrap();
    let (e2, _) = Engine::from_bytes(&bytes).unwrap();
    assert_eq!(e2.doc.strips.len(), 1, "ينحفظ بالملف");
}

/// معدّلات الخطوط: السُمك يكبّر الخط، الرجفة تتغير كل إطارين، الأطراف الرفيعة تقلل المساحة، والرسمة الأصلية ما تتغير.
#[test]
fn line_modifiers_non_destructive() {
    let mut e = Engine::new(Document::new("t", 200, 100, 24, 10));
    let pts: Vec<Pt> = (0..30).map(|i| Pt { x: 20.0 + i as f32 * 5.0, y: 50.0, p: 1.0 }).collect();
    let s = Stroke { id: 0, color: 0xFF000000, width: 8.0, brush: Brush::Marker, opacity: 1.0, points: pts.clone(), fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![s] }).unwrap();
    let area = |e: &Engine, f: f32| { let im = raster::rasterize(&e.doc, &render::draw_list(&e.doc, f, None), &Default::default(), 1.0, false); im.px.chunks(4).filter(|p| p[3] > 128).count() };
    let list = |e: &Engine, f: f32| render::draw_list(&e.doc, f, None);
    let base = area(&e, 0.0);
    e.call("set_line_mods", &json!({"layer": 1, "mods": [{"kind":"thickness","factor":2}]})).unwrap();
    let thick = area(&e, 0.0);
    assert!(thick as f32 > base as f32 * 1.7, "{base} → {thick}");
    e.call("set_line_mods", &json!({"layer": 1, "mods": [{"kind":"taper","amount":0.4}]})).unwrap();
    assert!((area(&e, 0.0) as f32) < base as f32 * 0.85, "أطراف رفيعة");
    e.call("set_line_mods", &json!({"layer": 1, "mods": [{"kind":"boil","amount":2,"every":2}]})).unwrap();
    assert_eq!(list(&e, 0.0), list(&e, 1.0), "نفس الرجفة داخل نفس الخطوة");
    assert_ne!(list(&e, 0.0), list(&e, 2.0), "تتغير كل إطارين");
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes[0].points, pts, "الرسمة الأصلية ما تغيّرت");
    e.call("set_line_mods", &json!({"layer": 1, "mods": []})).unwrap();
    assert_eq!(area(&e, 0.0), base);
}

/// التبلور يخلي خلايا غير منتظمة بلون وحد، والملصق يقلل درجات التدرّج.
#[test]
fn crystallize_and_posterize_effects() {
    let mut e = Engine::new(Document::new("t", 120, 60, 24, 1));
    let sq = json!({"id":0,"color":0xFF000000u32,"width":1,"brush":"marker","opacity":1,"closed":true,"fill":0xFFFF0000u32,
        "points":[{"x":0,"y":0,"p":1},{"x":120,"y":0,"p":1},{"x":120,"y":60,"p":1},{"x":0,"y":60,"p":1}]});
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![serde_json::from_value(sq).unwrap()] }).unwrap();
    e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"color2":0xFF0000FFu32,"angle":0}})).unwrap();
    let img = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false);
    let distinct = |im: &raster::Rgba| { let mut v: Vec<u32> = (0..120).map(|x| { let i = (30 * 120 + x) * 4; u32::from_le_bytes([im.px[i], im.px[i+1], im.px[i+2], 255]) }).collect(); v.dedup(); v.len() };
    let base = distinct(&img(&e));
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"posterize","levels":3}]})).unwrap();
    let p = distinct(&img(&e));
    assert!(p <= 6 && base > 30, "{base} → {p}");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"crystallize","size":16}]})).unwrap();
    let c = distinct(&img(&e));
    assert!(c < base / 3 && c >= 4, "{base} → {c}");
}

/// مجموعات المفاتيح: «الدوران بس» ما يسجّل موضع، و«كل الوضعية» يسجّل مفتاح لكل العظام.
#[test]
fn keying_sets_filter_channels() {
    let mut e = Engine::new(Document::new("t", 300, 300, 24, 30));
    let a = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 150, "y1": 100})).unwrap()["id"].as_u64().unwrap();
    let b = e.call("add_bone_world", &json!({"x0": 200, "y0": 200, "x1": 250, "y1": 200})).unwrap()["id"].as_u64().unwrap();
    let has = |e: &Engine, id: u64, ch: Channel| e.doc.tracks.iter().any(|t| t.target == Target::Bone(id) && t.channel == ch && !t.keys.is_empty());
    e.call("set_meta", &json!({"key": "keying", "value": "rot"})).unwrap();
    e.call("pose", &json!({"frame": 10, "bone": a, "x": 160, "y": 140, "mode": "move"})).unwrap();
    assert!(!has(&e, a, Channel::X), "الدوران بس: ما يسجّل موضع");
    e.call("pose", &json!({"frame": 10, "bone": a, "x": 100, "y": 160})).unwrap();
    assert!(has(&e, a, Channel::Rot));
    assert!(!has(&e, b, Channel::Rot));
    e.call("set_meta", &json!({"key": "keying", "value": "all"})).unwrap();
    e.call("set_meta", &json!({"key": "keying_whole", "value": "1"})).unwrap();
    e.call("pose", &json!({"frame": 20, "bone": a, "x": 160, "y": 100})).unwrap();
    assert!(has(&e, b, Channel::Rot) && has(&e, b, Channel::X), "كل الوضعية تسجّل العظمة الثانية");
}

/// شبكة التشويه: سحب نقطة الزاوية يحرك الرسمة قربها بس، ويتحرك بين مفتاحين، والرسمة الأصلية ما تتغير.
#[test]
fn lattice_deforms_and_animates() {
    let mut e = Engine::new(Document::new("t", 300, 300, 24, 30));
    let pts: Vec<Pt> = (0..=20).map(|i| Pt { x: 50.0 + i as f32 * 10.0, y: 150.0, p: 1.0 }).collect();
    let s = Stroke { id: 0, color: 0xFF000000, width: 6.0, brush: Brush::Marker, opacity: 1.0, points: pts.clone(), fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![s] }).unwrap();
    e.call("lattice_add", &json!({"layer": 1, "frame": 0, "cols": 3, "rows": 3})).unwrap();
    let ys = |e: &Engine, f: f32| { let l = e.doc.layer(1).unwrap(); let lt = l.lattice.as_ref().unwrap(); let o = lt.offsets_at(f);
        (lt.deform(&o, 50.0, 150.0).1, lt.deform(&o, 250.0, 150.0).1) };
    assert_eq!(ys(&e, 0.0), (150.0, 150.0));
    // النقطة 3 = يسار الوسط
    e.call("lattice_move", &json!({"layer": 1, "frame": 10, "index": 3, "dx": 0, "dy": -40})).unwrap();
    let (l10, r10) = ys(&e, 10.0);
    assert!(l10 < 120.0 && (r10 - 150.0).abs() < 1.0, "{l10} {r10}");
    let (l0, _) = ys(&e, 0.0); let (l5, _) = ys(&e, 5.0);
    assert!((l0 - 150.0).abs() < 1e-3 && l5 < 149.0 && l5 > l10, "يتحرك بين المفتاحين {l0} {l5}");
    let a = render::draw_list(&e.doc, 10.0, None); let b = render::draw_list(&e.doc, 0.0, None);
    assert_ne!(a, b);
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes[0].points, pts);
    let p = e.call("lattice_points", &json!({"layer": 1, "frame": 10})).unwrap();
    assert_eq!(p["points"].as_array().unwrap().len(), 9);
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.layer(1).unwrap().lattice.as_ref().unwrap().keys.is_empty());
}

/// وهج العدسة يضوّي عند المصدر وعلى الخط المقابل، وقوس قزح يرسم حلقة ملونة بس بمكانها.
#[test]
fn lens_flare_and_rainbow() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 1));
    let dot = json!({"id":0,"color":0xFF000000u32,"width":2,"brush":"marker","opacity":1,"closed":false,"fill":null,"points":[{"x":5,"y":5,"p":1},{"x":6,"y":5,"p":1}]});
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![serde_json::from_value(dot).unwrap()] }).unwrap();
    let img = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false);
    let a = |im: &raster::Rgba, x: usize, y: usize| im.px[(y * 200 + x) * 4 + 3];
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"lens_flare","x":40,"y":40,"size":60}]})).unwrap();
    let f = img(&e);
    assert!(a(&f, 40, 40) > 150, "المصدر يضوّي");
    assert!(a(&f, 160, 160) > 10, "حلقة على الجهة المقابلة");
    assert_eq!(a(&f, 180, 20), 0, "بعيد عن الخط");
    e.call("set_effects", &json!({"layer": 1, "effects": [{"kind":"rainbow","x":100,"y":200,"radius":80,"width":30,"opacity":0.8}]})).unwrap();
    let r = img(&e);
    assert!(a(&r, 100, 120) > 150, "وسط الحلقة");
    assert_eq!(a(&r, 100, 160), 0, "جوه الحلقة فارغ");
    let px = |x: usize, y: usize| (r.px[(y * 200 + x) * 4], r.px[(y * 200 + x) * 4 + 2]);
    let (outer, inner) = (px(100, 108), px(100, 132));
    assert!(outer.0 > outer.1 && inner.1 > inner.0, "برّه أحمر وجوه بنفسجي {outer:?} {inner:?}");
}

/// إيقاف الحركة: لقطة بشفافية خطوة تبين بس بإطارها (نفس مفاتيح التطبيق).
#[test]
fn stop_motion_frame_visible_only_on_its_frame() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 10));
    let png = raster::encode_png(&raster::Rgba { w: 4, h: 4, px: vec![255; 64] });
    let asset = e.add_asset("لقطة", "image/png", 4, 4, png);
    let id = e.call("add_image_layer", &json!({"asset": asset, "name": "لقطة 1"})).unwrap()["id"].as_u64().unwrap();
    for (f, v) in [(0.0, 0.0), (3.0, 1.0), (4.0, 0.0)] {
        e.exec(Command::SetKey { target: Target::Layer(id), channel: Channel::Opacity, frame: f, value: v, interp: Interp::Step }).unwrap();
    }
    let li = e.doc.layer_index(id).unwrap();
    let op = |f: f32| anim::evaluate(&e.doc, f).layer_opacity[li];
    assert_eq!((op(2.0), op(3.0), op(3.9), op(4.0), op(8.0)), (0.0, 1.0, 1.0, 0.0, 0.0));
}

/// تنظيف رسم ممسوح: خطين غامقين على ورق رمادي فاتح → خطين فكتور بمكانهم وبعرض قريب.
#[test]
fn cleanup_scan_traces_centerlines() {
    let (w, h) = (200usize, 120usize);
    let mut px = vec![235u8; w * h * 4];
    for i in 0..w * h { px[i * 4 + 3] = 255; }
    let mut ink = |x0: usize, x1: usize, y0: usize, y1: usize| for y in y0..y1 { for x in x0..x1 { let o = (y * w + x) * 4; px[o] = 30; px[o + 1] = 30; px[o + 2] = 30; } };
    ink(20, 180, 28, 34);   // خط أفقي سمكه 6
    ink(97, 103, 50, 110);  // خط عمودي سمكه 6
    let png = raster::encode_png(&raster::Rgba { w: w as u32, h: h as u32, px });
    let mut e = Engine::new(Document::new("t", 200, 120, 24, 1));
    let asset = e.add_asset("مسح", "image/png", w as u32, h as u32, png);
    let id = e.call("add_image_layer", &json!({"asset": asset, "scale": 1.0, "x": 100, "y": 60})).unwrap()["id"].as_u64().unwrap();
    let r = e.call("cleanup_scan", &json!({"layer": id, "min_len": 10})).unwrap();
    assert_eq!(r["strokes"].as_u64().unwrap(), 2, "{r}");
    let l = e.doc.layer(r["layer"].as_u64().unwrap()).unwrap();
    let ss = &l.cells[0].strokes;
    let horiz = ss.iter().find(|s| (s.points[0].y - s.points.last().unwrap().y).abs() < 3.0).expect("أفقي");
    assert!((horiz.points[0].y - 31.0).abs() < 2.0 && (horiz.width - 6.0).abs() < 2.5, "y={} w={}", horiz.points[0].y, horiz.width);
    let span = (horiz.points[0].x - horiz.points.last().unwrap().x).abs();
    assert!(span > 140.0, "{span}");
}

fn sline(id: u64, x0: f32, y0: f32, x1: f32, y1: f32, color: u32, w: f32) -> Stroke {
    let pts: Vec<Pt> = (0..=20).map(|i| { let t = i as f32 / 20.0; Pt { x: x0 + (x1 - x0) * t, y: y0 + (y1 - y0) * t, p: 1.0 } }).collect();
    Stroke { id, color, width: w, brush: Brush::Marker, opacity: 1.0, points: pts, fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

/// الخطاف: الطبقة المربوطة تتبع حركة الخطاف من إطار الربط، والسلسلة تنجمع، والحلقة ممنوعة.
#[test]
fn hooks_carry_attached_layers() {
    let mut e = Engine::new(Document::new("t", 300, 200, 24, 20));
    let b = e.call("exec", &json!({"op": "add_layer", "name": "كوب"})).unwrap()["id"].as_u64().unwrap();
    e.exec(Command::AddStrokes { layer: b, frame: 0, strokes: vec![sline(0, 10.0, 10.0, 20.0, 10.0, 0xFF000000, 4.0)] }).unwrap();
    let h = e.call("hook_add", &json!({"layer": 1, "frame": 0, "x": 50, "y": 50})).unwrap()["id"].as_u64().unwrap();
    e.call("hook_set", &json!({"layer": 1, "hook": h, "frame": 10, "x": 150, "y": 70})).unwrap();
    e.call("hook_attach", &json!({"layer": b, "to_layer": 1, "hook": h, "frame": 0})).unwrap();
    let off = |e: &Engine, f: f32| e.doc.hook_offset(e.doc.layer(b).unwrap(), f);
    assert_eq!(off(&e, 0.0), (0.0, 0.0));
    assert_eq!(off(&e, 5.0), (50.0, 10.0));
    assert_eq!(off(&e, 15.0), (100.0, 20.0));
    // يبين بالرسم: الخط انتقل 100 لليمين بالإطار 10
    let list = render::draw_list(&e.doc, 10.0, Some(b));
    let im = raster::rasterize(&e.doc, &list, &Default::default(), 1.0, false);
    let at = |x: usize, y: usize| im.px[(y * 300 + x) * 4 + 3];
    assert!(at(115, 30) > 128 && at(15, 10) == 0);
    // حلقة ممنوعة
    let h2 = e.call("hook_add", &json!({"layer": b, "frame": 0, "x": 15, "y": 10})).unwrap()["id"].as_u64().unwrap();
    assert!(e.call("hook_attach", &json!({"layer": 1, "to_layer": b, "hook": h2, "frame": 0})).is_err());
    let hs = e.call("hooks", &json!({"layer": 1, "frame": 10})).unwrap();
    assert_eq!(hs["hooks"][0]["keyed"], true);
    e.call("hook_attach", &json!({"layer": b, "to_layer": null})).unwrap();
    assert_eq!(off(&e, 10.0), (0.0, 0.0));
}

/// النقوش: شطرنج ونقاط وخطوط تطلع لونين متناوبين بنفس الشكل.
#[test]
fn pattern_fills() {
    let mut e = Engine::new(Document::new("t", 64, 64, 24, 1));
    let sq = json!({"id":0,"color":0x00000000u32,"width":0,"brush":"marker","opacity":1,"closed":true,"fill":0xFFFFFFFFu32,
        "points":[{"x":0,"y":0,"p":1},{"x":64,"y":0,"p":1},{"x":64,"y":64,"p":1},{"x":0,"y":64,"p":1}]});
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![serde_json::from_value(sq).unwrap()] }).unwrap();
    let px = |e: &Engine, x: usize, y: usize| { let im = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false); im.px[(y * 64 + x) * 4] };
    e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"color2":0xFF000000u32,"pattern":3,"size":16}})).unwrap();
    assert!(px(&e, 8, 8) > 200 && px(&e, 24, 8) < 50 && px(&e, 24, 24) > 200, "شطرنج");
    e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"color2":0xFF000000u32,"pattern":1,"size":16}})).unwrap();
    assert!(px(&e, 4, 30) < 50 && px(&e, 12, 30) > 200, "خطوط");
    e.call("set_gradient", &json!({"layer":1,"frame":0,"gradient":{"color2":0xFF000000u32,"pattern":2,"size":16}})).unwrap();
    assert!(px(&e, 8, 8) < 50 && px(&e, 1, 1) > 200, "نقاط");
}

/// الخط الفني: قلم الخط عريض عمودي على رأس القلم ورفيع بموازاته، والفرشاة الصينية أطرافها رفيعة.
#[test]
fn artistic_line_styles() {
    let mut pts_h: Vec<(f32, f32, f32)> = (0..20).map(|i| (i as f32 * 5.0, 0.0, 1.0)).collect();
    let mut pts_v: Vec<(f32, f32, f32)> = (0..20).map(|i| (0.0, i as f32 * 5.0, 1.0)).collect();
    let mods = vec![LineMod::Calligraphy { angle: 0.0, ratio: 0.2 }];
    let (mut w, mut mh, mut mv) = (10.0, vec![], vec![]);
    apply_line_mods(&mods, 0, 1, &mut pts_h, &mut w, &mut mh);
    apply_line_mods(&mods, 0, 1, &mut pts_v, &mut w, &mut mv);
    assert!((mh[10] - 0.2).abs() < 0.01 && (mv[10] - 1.0).abs() < 0.01, "{} {}", mh[10], mv[10]);
    let mut pts = pts_h.clone(); let mut mi = vec![];
    apply_line_mods(&[LineMod::InkBrush { amount: 1.0 }], 0, 7, &mut pts, &mut w, &mut mi);
    assert!(mi[0] < mi[10] * 0.5 && mi[19] < mi[10] * 0.5, "{:?}", mi);
}

/// الإصبع: يسحب الخطوط ويخلط ألوانها؛ والتراجع يرجّعها.
#[test]
fn smudge_drags_and_blends() {
    let mut e = Engine::new(Document::new("t", 200, 100, 24, 1));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 20.0, 50.0, 100.0, 50.0, 0xFFFF0000, 6.0), sline(0, 20.0, 58.0, 100.0, 58.0, 0xFF0000FF, 6.0)] }).unwrap();
    let before = e.doc.layer(1).unwrap().cells[0].strokes.clone();
    let n = e.call("sculpt", &json!({"layer": 1, "frame": 0, "x": 60, "y": 54, "r": 20, "mode": "smudge", "strength": 1.0, "dx": 0, "dy": 10})).unwrap();
    assert_eq!(n, 2);
    let after = &e.doc.layer(1).unwrap().cells[0].strokes;
    let red = after[0].color; let blue = after[1].color;
    assert!((red >> 16) & 0xFF < 255 && red & 0xFF > 0, "الأحمر صار بي أزرق: {red:08x}");
    assert!(blue & 0xFF < 255 && (blue >> 16) & 0xFF > 0, "{blue:08x}");
    assert!(after[0].points[10].y > 52.0, "انسحب لجوه");
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes, before);
}

/// محرر العقد: المؤثر المطفي ما يأثر، وترجع تشغّله بدون ما تضيع إعداداته.
#[test]
fn node_fx_bypass() {
    let mut e = Engine::new(Document::new("t", 80, 40, 24, 1));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 10.0, 20.0, 70.0, 20.0, 0xFF000000, 6.0)] }).unwrap();
    let img = |e: &Engine| raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false).px;
    let plain = img(&e);
    let fx = json!([{"kind":"blur","radius":4},{"kind":"posterize","levels":2}]);
    e.call("set_effects", &json!({"layer": 1, "effects": fx})).unwrap();
    let on = img(&e);
    assert_ne!(on, plain);
    e.call("set_effects", &json!({"layer": 1, "effects": fx, "off": [true, true]})).unwrap();
    assert_eq!(img(&e), plain, "كلهن مطفيات = بدون مؤثر");
    assert_eq!(e.doc.layer(1).unwrap().effects.len(), 2, "الإعدادات باقية");
    e.call("set_effects", &json!({"layer": 1, "effects": fx, "off": [false, false]})).unwrap();
    assert_eq!(img(&e), on);
}

#[test]
fn blend_modes_match_standard_formulas() {
    use risha_core::raster::blend_fn;
    let s = [0.8, 0.2, 0.5]; let d = [0.5, 0.5, 0.25];
    let close = |a: [f32; 3], b: [f32; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4);
    assert!(close(blend_fn(1, s, d), [0.4, 0.1, 0.125]));                 // ضرب
    assert!(close(blend_fn(2, s, d), [0.9, 0.6, 0.625]));                 // شاشة
    assert!(close(blend_fn(5, s, d), [0.5, 0.2, 0.25]));                  // تغميق
    assert!(close(blend_fn(6, s, d), [0.8, 0.5, 0.5]));                   // تفتيح
    assert!(close(blend_fn(11, s, d), [0.3, 0.3, 0.25]));                 // فرق
    assert!(close(blend_fn(12, s, d), [0.5, 0.5, 0.5]));                  // استبعاد
    assert!(close(blend_fn(4, s, d), [0.8, 0.2, 0.25]));                  // تراكب: الخلفية ≤ 0.5 ← 2·s·d
    // إضاءة: يحافظ على لون الخلفية ويأخذ إضاءة الطبقة
    let l = blend_fn(16, s, d);
    let lum = |c: [f32; 3]| 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
    assert!((lum(l) - lum(s)).abs() < 1e-3);
    // لون: يحافظ على إضاءة الخلفية
    assert!((lum(blend_fn(15, s, d)) - lum(d)).abs() < 1e-3);
    // كل الأنماط تنقرا وتنكتب بالملف
    for name in ["overlay","darken","lighten","color_dodge","color_burn","hard_light","soft_light","difference","exclusion","hue","saturation","color","luminosity"] {
        let b: risha_core::model::Blend = serde_json::from_str(&format!("\"{name}\"")).unwrap();
        assert_eq!(serde_json::to_string(&b).unwrap(), format!("\"{name}\""));
    }
}

/// أنماط الخط: المتقطع يطلع قطع بفراغات، المنقّط نقاط، والمتعرج يزيح النقاط عن الخط.
#[test]
fn line_styles_dash_dot_zigzag() {
    let mut e = Engine::new(Document::new("t", 300, 300, 24, 1));
    for (i, y) in [40.0, 100.0, 160.0, 220.0].iter().enumerate() {
        let l = if i == 0 { 1 } else { e.call("exec", &json!({"op": "add_layer", "name": format!("l{i}")})).unwrap()["id"].as_u64().unwrap() };
        e.exec(Command::AddStrokes { layer: l, frame: 0, strokes: vec![sline(0, 20.0, *y, 280.0, *y, 0xFF000000, 6.0)] }).unwrap();
        let style = [0u8, 1, 3, 4][i];
        e.call("set_line_mods", &json!({"layer": l, "mods": [{"kind": "style", "style": style, "size": 20, "gap": 10}]})).unwrap();
    }
    let d = render::draw_list(&e.doc, 0.0, None);
    // نعد القطع لكل طبقة عن طريق الرسم الفعلي: صف البكسلات على طول الخط
    let img = raster::rasterize(&e.doc, &d, &Default::default(), 1.0, false);
    if let Ok(p) = std::env::var("STYLE_PNG") { std::fs::write(p, raster::encode_png(&raster::rasterize(&e.doc, &d, &Default::default(), 1.0, true))).unwrap(); }
    let a = |x: usize, y: usize| img.px[(y * 300 + x) * 4 + 3] > 128;
    let row = |y: usize| (20..280).map(|x| a(x, y)).collect::<Vec<_>>();
    let runs = |r: &[bool]| r.windows(2).filter(|w| !w[0] && w[1]).count() + if r[0] { 1 } else { 0 };
    let dashed = runs(&row(40)); let dotted = runs(&row(100));
    assert!(dashed >= 7 && dashed <= 11, "المتقطع {dashed} قطعة");
    assert!(dotted >= 15, "المنقّط {dotted} نقطة");
    // المتعرج: يطلع حبر فوق وجوه الخط الأصلي
    let up = (20..280).any(|x| a(x, 160 - 6)); let down = (20..280).any(|x| a(x, 160 + 6));
    assert!(up && down, "المتعرج لازم يطلع فوق وجوه");
    let wave_up = (20..280).any(|x| a(x, 220 - 8));
    assert!(wave_up, "المتموّج");
}

/// إعادة التوقيت: الرسمات تصير على الاثنين بدون ما تنمسح، والذهاب والإياب يرجع الحركة لأولها.
#[test]
fn retime_and_ping_pong() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 40));
    for f in 0..4 { if f > 0 { e.exec(Command::AddCell { layer: 1, frame: f, copy: false }).unwrap(); } e.exec(Command::AddStrokes { layer: 1, frame: f, strokes: vec![sline(0, 10.0 + f as f32 * 10.0, 50.0, 20.0 + f as f32 * 10.0, 50.0, 0xFF000000, 3.0)] }).unwrap(); }
    e.call("retime", &json!({"layer": 1, "hold": 2})).unwrap();
    let frames: Vec<u32> = e.doc.layer(1).unwrap().cells.iter().map(|c| c.frame).collect();
    assert_eq!(frames, vec![0, 2, 4, 6]);
    e.call("ping_pong", &json!({"layer": 1})).unwrap();
    let l = e.doc.layer(1).unwrap();
    let frames: Vec<u32> = l.cells.iter().map(|c| c.frame).collect();
    assert_eq!(frames, vec![0, 2, 4, 6, 8, 10]);
    // الإطار 8 نسخة من الرسمة الثالثة (إطار 4)، و10 نسخة الثانية
    assert_eq!(l.cells[4].strokes[0].points, l.cells[2].strokes[0].points);
    assert_eq!(l.cells[5].strokes[0].points, l.cells[1].strokes[0].points);
    assert_ne!(l.cells[4].strokes[0].id, l.cells[2].strokes[0].id);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layer(1).unwrap().cells.len(), 4);
    assert!(e.call("retime", &json!({"layer": 1, "hold": 12})).is_err(), "ما يكفي إطارات");
}

/// مسار الحركة المرسوم: الرسمة تلصق ببداية الخط وتوصل لنهايته، وبالنص تكون على الخط.
#[test]
fn follow_drawn_path() {
    let mut e = Engine::new(Document::new("t", 400, 300, 24, 25));
    // كرة صغيرة حول (50,50)
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 45.0, 50.0, 55.0, 50.0, 0xFF000000, 6.0)] }).unwrap();
    let pl = e.call("exec", &json!({"op": "add_layer", "name": "مسار"})).unwrap()["id"].as_u64().unwrap();
    // مسار على شكل L: من (100,200) يمين لـ(300,200) ثم فوق لـ(300,100)
    let pts: Vec<Pt> = (0..=20).map(|i| Pt { x: 100.0 + i as f32 * 10.0, y: 200.0, p: 1.0 }).chain((1..=10).map(|i| Pt { x: 300.0, y: 200.0 - i as f32 * 10.0, p: 1.0 })).collect();
    e.exec(Command::AddStrokes { layer: pl, frame: 0, strokes: vec![Stroke { id: 0, color: 0xFF0000FF, width: 2.0, brush: Brush::Marker, opacity: 1.0, points: pts, fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }] }).unwrap();
    let r = e.call("follow_path", &json!({"layer": 1, "path_layer": pl, "from": 0, "to": 24, "orient": true})).unwrap();
    assert_eq!(r["keys"], 25);
    let center = |e: &Engine, f: f32| { let b = render::strokes_bbox(&e.doc, f, 1, &[]).unwrap(); let c = ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0); render::layer_motion_at(&e.doc, f, 1).map_or(c, |m| m.apply(c.0, c.1)) };
    let c0 = center(&e, 0.0); assert!((c0.0 - 100.0).abs() < 1.5 && (c0.1 - 200.0).abs() < 1.5, "{c0:?}");
    let c24 = center(&e, 24.0); assert!((c24.0 - 300.0).abs() < 1.5 && (c24.1 - 100.0).abs() < 1.5, "{c24:?}");
    let c8 = center(&e, 8.0); assert!((c8.1 - 200.0).abs() < 1.5 && c8.0 > 150.0 && c8.0 < 260.0, "{c8:?}");
    // بالجزء العمودي الخط يلف 90 درجة فيصير عمودي (orient)
    let m = render::layer_motion_at(&e.doc, 22.0, 1).unwrap();
    let (a, b) = (m.apply(45.0, 50.0), m.apply(55.0, 50.0));
    assert!((a.1 - b.1).abs() > (a.0 - b.0).abs(), "لازم يلف: {a:?} {b:?}");
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.layer(1).unwrap().pivot.is_none() && e.doc.tracks.iter().all(|t| t.target != Target::Layer(1)));
}

/// الرموز: النسخة ترسم رسمة الأصل بمكان ثاني، تعديل الأصل يبين بالنسخة، والرسم على النسخة ممنوع، والفك يخليها مستقلة.
#[test]
fn symbols_are_live_instances() {
    let mut e = Engine::new(Document::new("t", 400, 200, 24, 10));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 40.0, 100.0, 60.0, 100.0, 0xFF000000, 8.0)] }).unwrap();
    let inst = e.call("symbol_instance", &json!({"layer": 1, "dx": 200, "dy": 0})).unwrap()["id"].as_u64().unwrap();
    let alpha_at = |e: &Engine, x: usize, y: usize| { let im = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false); im.px[(y * 400 + x) * 4 + 3] };
    assert!(alpha_at(&e, 50, 100) > 128 && alpha_at(&e, 250, 100) > 128, "الأصل والنسخة");
    // تعديل الأصل: نضيف خط ثاني فيبين بالنسخة
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 50.0, 60.0, 50.0, 80.0, 0xFF000000, 6.0)] }).unwrap();
    assert!(alpha_at(&e, 250, 70) > 128, "التعديل لازم يبين بالنسخة");
    assert!(e.exec(Command::AddStrokes { layer: inst, frame: 0, strokes: vec![sline(0, 1.0, 1.0, 5.0, 5.0, 0xFF000000, 2.0)] }).is_err());
    e.call("symbol_unlink", &json!({"layer": inst})).unwrap();
    let l = e.doc.layer(inst).unwrap();
    assert!(l.symbol_of.is_none() && l.cells[0].strokes.len() == 2);
    // بعد الفك تعديل الأصل ما يأثر
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 40.0, 150.0, 60.0, 150.0, 0xFF000000, 6.0)] }).unwrap();
    assert!(alpha_at(&e, 250, 150) < 30);
    e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap();
    assert!(e.doc.layer(inst).unwrap().symbol_of.is_some());
}

/// تحويل مربع لدائرة: بالنص الشكل ما يلتوي (كل النقاط قريبة من المركز بمسافة معقولة، وما في تقاطع للنص).
#[test]
fn shape_tween_square_to_circle_no_twist() {
    use risha_core::strokeops::inbetween;
    let sq: Vec<Pt> = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)].iter().map(|&(x, y)| Pt { x: x + 50.0, y: y + 50.0, p: 1.0 }).collect();
    // دائرة تبدأ من نقطة ثانية وبالاتجاه المعاكس (أسوأ حالة)
    let ci: Vec<Pt> = (0..40).map(|i| { let a = -(i as f32) / 40.0 * std::f32::consts::TAU + 2.0; Pt { x: 100.0 + 50.0 * a.cos(), y: 100.0 + 50.0 * a.sin(), p: 1.0 } }).collect();
    let mk = |pts: Vec<Pt>| Stroke { id: 1, color: 0xFF000000, width: 2.0, brush: Brush::Marker, opacity: 1.0, points: pts, fill: Some(0xFFFF0000), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
    let mid = &inbetween(&[mk(sq)], &[mk(ci)], 0.5, |t| t)[0];
    // كل نقطة بالنص بعيدة عن المركز بين 40 و72 (ما تنطوي على المركز)
    for p in &mid.points { let r = ((p.x - 100.0).powi(2) + (p.y - 100.0).powi(2)).sqrt(); assert!(r > 40.0 && r < 72.0, "نقطة ملتوية r={r}"); }
}

/// العمليات على الأشكال: طرح مربع صغير من مربع كبير يخلّي فتحة، والتوحيد يجمعهم، والتقاطع يبقي المشترك.
#[test]
fn shape_boolean_ops_render_correctly() {
    let sq = |x0: f32, y0: f32, s: f32| -> Stroke { let pts = vec![Pt { x: x0, y: y0, p: 1.0 }, Pt { x: x0 + s, y: y0, p: 1.0 }, Pt { x: x0 + s, y: y0 + s, p: 1.0 }, Pt { x: x0, y: y0 + s, p: 1.0 }];
        Stroke { id: 0, color: 0xFF000000, width: 0.0, brush: Brush::Marker, opacity: 1.0, points: pts, fill: Some(0xFFFF0000), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None } };
    let alpha = |e: &Engine, x: usize, y: usize| { let im = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, false); im.px[(y * 200 + x) * 4 + 3] };
    let setup = || { let mut e = Engine::new(Document::new("t", 200, 200, 24, 1));
        let r = e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sq(20.0, 20.0, 120.0), sq(60.0, 60.0, 40.0)] }).unwrap();
        let ids: Vec<u64> = serde_json::from_value(r["ids"].clone()).unwrap(); (e, ids) };
    // طرح: فتحة بالنص
    let (mut e, ids) = setup();
    assert_eq!(e.call("shape_boolean", &json!({"layer": 1, "frame": 0, "ids": ids, "op": "subtract"})).unwrap(), 1);
    assert!(alpha(&e, 30, 30) > 200, "الحافة مملوءة"); assert!(alpha(&e, 80, 80) < 30, "النص لازم فتحة");
    // تقاطع: يبقى بس المربع الصغير
    let (mut e, ids) = setup();
    e.call("shape_boolean", &json!({"layer": 1, "frame": 0, "ids": ids, "op": "intersect"})).unwrap();
    assert!(alpha(&e, 80, 80) > 200 && alpha(&e, 30, 30) < 30);
    // توحيد مربعين منفصلين جزئياً: شكل واحد
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 1));
    let r = e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sq(20.0, 20.0, 60.0), sq(60.0, 60.0, 60.0)] }).unwrap();
    let ids: Vec<u64> = serde_json::from_value(r["ids"].clone()).unwrap();
    assert_eq!(e.call("shape_boolean", &json!({"layer": 1, "frame": 0, "ids": ids, "op": "union"})).unwrap(), 1);
    assert!(alpha(&e, 30, 30) > 200 && alpha(&e, 110, 110) > 200 && alpha(&e, 110, 30) < 30);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes.len(), 2);
    // تحويل خط لشكل
    let r = e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 10.0, 180.0, 190.0, 180.0, 0xFF0000FF, 10.0)] }).unwrap();
    let id = r["ids"][0].as_u64().unwrap();
    e.call("outline_stroke", &json!({"layer": 1, "frame": 0, "ids": [id]})).unwrap();
    let s = e.doc.layer(1).unwrap().cells[0].strokes.last().unwrap().clone();
    assert!(s.fill == Some(0xFF0000FF) && s.closed);
    assert!(alpha(&e, 100, 180) > 200 && alpha(&e, 100, 190) < 30);
}

/// نقل المحدد لطبقة ثانية: يختفي من الأولى ويظهر بالثانية، والتراجع يرجعه.
#[test]
fn move_selection_to_other_layer() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 1));
    let r = e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 1.0, 1.0, 9.0, 9.0, 0xFF000000, 2.0), sline(0, 20.0, 20.0, 30.0, 30.0, 0xFF000000, 2.0)] }).unwrap();
    let ids: Vec<u64> = serde_json::from_value(r["ids"].clone()).unwrap();
    let l2 = e.call("exec", &json!({"op": "add_layer", "name": "ب"})).unwrap()["id"].as_u64().unwrap();
    e.call("move_strokes_to_layer", &json!({"layer": 1, "to": l2, "frame": 0, "ids": [ids[1]]})).unwrap();
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes.len(), 1);
    assert_eq!(e.doc.layer(l2).unwrap().cells[0].strokes.len(), 1);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layer(1).unwrap().cells[0].strokes.len(), 2);
    assert_eq!(e.doc.layer(l2).unwrap().cells[0].strokes.len(), 0);
}

/// الخط الذكي: خط عوج يصير مستقيم، دائرة مرسومة باليد تصير دائرة، مربع يصير مستطيل، وخربشة تبقى مثل ما هي.
#[test]
fn smart_stroke_recognizes_shapes() {
    use risha_core::strokeops::recognize_shape;
    let wob = |i: usize| ((i * 7919) % 13) as f32 / 13.0 - 0.5;
    let line: Vec<Pt> = (0..40).map(|i| Pt { x: i as f32 * 5.0, y: 100.0 + wob(i) * 4.0, p: 1.0 }).collect();
    assert_eq!(recognize_shape(&line).unwrap().0, "line");
    let circ: Vec<Pt> = (0..60).map(|i| { let t = i as f32 / 58.0 * std::f32::consts::TAU; let r = 50.0 + wob(i) * 5.0; Pt { x: 100.0 + r * t.cos(), y: 100.0 + r * t.sin(), p: 1.0 } }).collect();
    assert_eq!(recognize_shape(&circ).unwrap().0, "circle");
    let mut sq = vec![];
    for (a, b) in [((0.0, 0.0), (100.0, 0.0)), ((100.0, 0.0), (100.0, 100.0)), ((100.0, 100.0), (0.0, 100.0)), ((0.0, 100.0), (0.0, 3.0))] {
        for i in 0..15 { let t = i as f32 / 15.0; sq.push(Pt { x: a.0 + (b.0 - a.0) * t + wob(i) * 2.0, y: a.1 + (b.1 - a.1) * t + wob(i + 3) * 2.0, p: 1.0 }); }
    }
    let (k, p, closed) = recognize_shape(&sq).unwrap();
    assert!(k == "rectangle" && p.len() == 4 && closed, "{k}");
    let scribble: Vec<Pt> = (0..50).map(|i| Pt { x: (i * 37 % 100) as f32, y: (i * 53 % 100) as f32, p: 1.0 }).collect();
    assert!(recognize_shape(&scribble).is_none());
}

/// خطوط التركيز: تنرسم حول النقطة وتترك النص فاضي.
#[test]
fn speed_lines_leave_focus_empty() {
    let mut e = Engine::new(Document::new("t", 300, 300, 24, 1));
    let n = e.call("speed_lines", &json!({"layer": 1, "frame": 0, "x": 150, "y": 150, "count": 80, "inner": 0.3})).unwrap();
    assert_eq!(n, 80);
    let img = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &Default::default(), 1.0, true);
    if let Ok(p) = std::env::var("SPEED_PNG") { std::fs::write(p, raster::encode_png(&img)).unwrap(); }
    let a = |x: usize, y: usize| img.px[(y * 300 + x) * 4];
    assert!(a(150, 150) > 200, "النص لازم فاضي (أبيض)");
    let dark = (0..300).filter(|&x| a(x, 5) < 128).count();
    assert!(dark > 10, "الأطراف فيها خطوط: {dark}");
    let m = e.call("speed_lines", &json!({"layer": 1, "frame": 0, "x": 150, "y": 150, "count": 30, "kind": "parallel", "angle": 0})).unwrap();
    assert_eq!(m, 30);
}

/// التعبئة من طبقة مرجع: الخطوط بطبقة والتلوين بطبقة ثانية فاضية.
#[test]
fn bucket_fill_from_reference_layers() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 1));
    let sq: Vec<Pt> = [(50.0, 50.0), (150.0, 50.0), (150.0, 150.0), (50.0, 150.0)].iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect();
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![Stroke { id: 0, color: 0xFF000000, width: 4.0, brush: Brush::Marker, opacity: 1.0, points: sq, fill: None, closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }] }).unwrap();
    let col = e.call("exec", &json!({"op": "add_layer", "name": "تلوين", "index": 0})).unwrap()["id"].as_u64().unwrap();
    assert!(e.call("bucket_fill", &json!({"layer": col, "frame": 0, "x": 100, "y": 100, "color": 0xFFFF0000u32})).is_err());
    e.call("bucket_fill", &json!({"layer": col, "frame": 0, "x": 100, "y": 100, "color": 0xFFFF0000u32, "ref_all": true})).unwrap();
    let s = &e.doc.layer(col).unwrap().cells[0].strokes;
    assert_eq!(s.len(), 1);
    let xs: Vec<f32> = s[0].points.iter().map(|p| p.x).collect();
    let (mn, mx) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max));
    assert!(mn > 45.0 && mx < 155.0 && mx - mn > 90.0, "{mn} {mx}");
}

/// قص الزايد: خط أفقي يتقاطع ويا خطين عموديين؛ نلمس النص فينمسح الجزء بينهم بس.
#[test]
fn vector_trim_between_intersections() {
    let mut e = Engine::new(Document::new("t", 300, 200, 24, 1));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![
        sline(0, 0.0, 100.0, 300.0, 100.0, 0xFF000000, 3.0), sline(0, 100.0, 0.0, 100.0, 200.0, 0xFF000000, 3.0), sline(0, 200.0, 0.0, 200.0, 200.0, 0xFF000000, 3.0)] }).unwrap();
    assert_eq!(e.call("trim_stroke", &json!({"layer": 1, "frame": 0, "x": 150, "y": 101})).unwrap(), 2);
    let ss = &e.doc.layer(1).unwrap().cells[0].strokes;
    let horiz: Vec<&Stroke> = ss.iter().filter(|s| (s.points[0].y - 100.0).abs() < 0.5 && (s.points.last().unwrap().y - 100.0).abs() < 0.5).collect();
    assert_eq!(horiz.len(), 2);
    let ends: Vec<(f32, f32)> = horiz.iter().map(|s| (s.points[0].x, s.points.last().unwrap().x)).collect();
    assert!(ends.iter().any(|&(a, b)| a.abs() < 0.5 && (b - 100.0).abs() < 0.5), "{ends:?}");
    assert!(ends.iter().any(|&(a, b)| (a - 200.0).abs() < 0.5 && (b - 300.0).abs() < 0.5), "{ends:?}");
}

/// المعادلات: sin تطلع مفاتيح صحيحة، wiggle ناعمة ومحدودة، والمعادلة الغلط ترجع خطأ عربي.
#[test]
fn expressions_bake_keys() {
    use risha_core::expr::{eval, Ctx};
    let cx = Ctx { t: 0.5, f: 12.0, fps: 24.0, seed: 1 };
    assert!((eval("sin(t*pi)*30 + 2^3", &cx).unwrap() - 38.0).abs() < 1e-3);
    assert!((eval("clamp(f*10, 0, 100) % 7", &cx).unwrap() - 2.0).abs() < 1e-3);
    assert!(eval("sin(", &cx).is_err() && eval("foo(1)", &cx).is_err());
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 48));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 90.0, 100.0, 110.0, 100.0, 0xFF000000, 4.0)] }).unwrap();
    let n = e.call("bake_expression", &json!({"target": {"type": "layer", "id": 1}, "channel": "y", "expr": "sin(t*2*pi)*40"})).unwrap();
    assert_eq!(n, 48);
    let y6 = e.call("layer_motion", &json!({"layer": 1, "frame": 6})).unwrap()[1].as_f64().unwrap();
    assert!((y6 - 40.0).abs() < 0.5, "{y6}");
    e.call("bake_expression", &json!({"target": {"type": "layer", "id": 1}, "channel": "x", "expr": "wiggle(3, 10)"})).unwrap();
    let xs: Vec<f64> = (0..48).map(|f| e.call("layer_motion", &json!({"layer": 1, "frame": f})).unwrap()[0].as_f64().unwrap()).collect();
    assert!(xs.iter().all(|x| x.abs() <= 10.01) && xs.windows(2).all(|w| (w[1] - w[0]).abs() < 6.0) && xs.iter().any(|x| x.abs() > 1.0));
    // المكرّر: 5 نسخ بدائرة ويتراجع مرة وحدة
    let r = e.call("duplicate_symbol", &json!({"layer": 1, "kind": "circle", "count": 5, "spacing": 60})).unwrap();
    assert_eq!(r["ids"].as_array().unwrap().len(), 5);
    assert_eq!(e.doc.layers.len(), 6);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers.len(), 1);
}

/// يبني ملف PSD صغير حسب المواصفات: طبقتين (وحدة مضغوطة PackBits ووحدة خام)، اسم عربي، وقص.
fn tiny_psd() -> Vec<u8> {
    let be16 = |v: &mut Vec<u8>, x: u16| v.extend_from_slice(&x.to_be_bytes());
    let be32 = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_be_bytes());
    let (w, h) = (40u32, 20u32);
    let mut out = b"8BPS".to_vec(); be16(&mut out, 1); out.extend_from_slice(&[0; 6]); be16(&mut out, 4); be32(&mut out, h); be32(&mut out, w); be16(&mut out, 8); be16(&mut out, 3);
    be32(&mut out, 0); be32(&mut out, 0);
    // طبقتين: الأولى (تحت) مربع أحمر 10..30 × 5..15، الثانية مقصوصة عليها خضراء بكل اللوحة
    let layers: Vec<([i32; 4], [u8; 4], u8, &str, bool)> = vec![([5, 10, 15, 30], [255, 0, 0, 255], 0, "قاعدة", true), ([0, 0, 20, 40], [0, 255, 0, 255], 1, "ظل", false)];
    let mut info = vec![]; be16(&mut info, 2);
    let mut chan_data = vec![];
    for (r, c, clip, name, rle) in &layers {
        for v in r { be32(&mut info, *v as u32); }
        let (lw, lh) = ((r[3] - r[1]) as usize, (r[2] - r[0]) as usize);
        be16(&mut info, 4);
        let mut per = vec![];
        for (k, id) in [(0usize, 0i16), (1, 1), (2, 2), (3, -1)] {
            let mut d = vec![];
            if *rle {
                be16(&mut d, 1);
                let row = [((-(lw as i32 - 1)) as i8) as u8, c[k]]; // تكرار
                for _ in 0..lh { be16(&mut d, 2); }
                for _ in 0..lh { d.extend_from_slice(&row); }
            } else { be16(&mut d, 0); d.extend(std::iter::repeat(c[k]).take(lw * lh)); }
            per.push((id, d));
        }
        for (id, d) in &per { be16(&mut info, *id as u16); be32(&mut info, d.len() as u32); }
        info.extend_from_slice(b"8BIMnorm"); info.push(255); info.push(*clip); info.push(0); info.push(0);
        let mut extra = vec![]; be32(&mut extra, 0); be32(&mut extra, 0);
        extra.push(3); extra.extend_from_slice(b"abc"); // اسم باسكال مبطّن لـ4
        let u: Vec<u16> = name.encode_utf16().collect();
        let mut lu = vec![]; be32(&mut lu, u.len() as u32); for x in &u { be16(&mut lu, *x); } if lu.len() % 2 == 1 { lu.push(0); }
        extra.extend_from_slice(b"8BIMluni"); be32(&mut extra, lu.len() as u32); extra.extend_from_slice(&lu);
        be32(&mut info, extra.len() as u32); info.extend_from_slice(&extra);
        for (_, d) in per { chan_data.extend(d); }
    }
    info.extend(chan_data);
    let mut lm = vec![]; be32(&mut lm, info.len() as u32); lm.extend(info); be32(&mut lm, 0);
    be32(&mut out, lm.len() as u32); out.extend(lm);
    be16(&mut out, 0); out.extend(std::iter::repeat(255).take((w * h * 4) as usize));
    out
}

#[test]
fn psd_layers_import() {
    let (bytes, fmt, notes) = risha_core::import::import_any("رسمة.psd", &tiny_psd()).unwrap();
    assert_eq!(fmt, "Photoshop PSD");
    let e = Engine::from_bytes(&bytes).unwrap().0;
    assert_eq!(e.doc.layers.len(), 2, "{notes:?}");
    assert_eq!(e.doc.layers[0].name, "قاعدة"); assert_eq!(e.doc.layers[1].name, "ظل");
    assert_eq!(e.doc.layers[1].clip, Some(e.doc.layers[0].id));
    let img = raster::rasterize(&e.doc, &render::draw_list(&e.doc, 0.0, None), &raster::decode_assets(&e.assets), 1.0, false);
    let at = |x: f32, y: f32| { let (x, y) = ((x / 40.0 * img.w as f32) as usize, (y / 20.0 * img.h as f32) as usize); let i = (y * img.w as usize + x) * 4; [img.px[i], img.px[i + 1], img.px[i + 2], img.px[i + 3]] };
    // داخل المربع: الأخضر مقصوص فوقه فيبين أخضر؛ برّا المربع: شفاف لأن الأخضر مقصوص
    let inside = at(20.0, 10.0); let outside = at(3.0, 3.0);
    assert!(inside[1] > 200 && inside[0] < 60 && inside[3] > 200, "{inside:?}");
    assert!(outside[3] < 20, "{outside:?}");
}

/// دمج للأسفل: الرسمات تنضم حسب التوقيت والطبقة العليا تنحذف، والتراجع يرجّع كلشي. والتفريغ يمسح رسمة الإطار بس.
#[test]
fn merge_down_and_clear_layer() {
    let mut e = Engine::new(Document::new("t", 200, 200, 24, 24));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 10.0, 10.0, 50.0, 10.0, 0xFF000000, 3.0)] }).unwrap();
    let top = e.call("exec", &json!({"op": "add_layer", "name": "فوق"})).unwrap();
    let _ = top;
    let tid = e.doc.layers[1].id;
    e.exec(Command::AddStrokes { layer: tid, frame: 0, strokes: vec![sline(0, 10.0, 50.0, 50.0, 50.0, 0xFFFF0000, 3.0)] }).unwrap();
    e.exec(Command::AddCell { layer: tid, frame: 12, copy: false }).unwrap();
    e.exec(Command::AddStrokes { layer: tid, frame: 12, strokes: vec![sline(0, 10.0, 90.0, 50.0, 90.0, 0xFFFF0000, 3.0)] }).unwrap();
    assert_eq!(e.call("merge_down", &json!({"layer": tid})).unwrap(), 1);
    assert_eq!(e.doc.layers.len(), 1);
    let l = &e.doc.layers[0];
    assert_eq!(l.cells.iter().map(|c| (c.frame, c.strokes.len())).collect::<Vec<_>>(), vec![(0, 2), (12, 2)]);
    let mut ids: Vec<u64> = l.cells.iter().flat_map(|c| c.strokes.iter().map(|s| s.id)).collect(); let n = ids.len(); ids.sort(); ids.dedup(); assert_eq!(ids.len(), n);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers.len(), 2);
    assert_eq!(e.call("clear_layer", &json!({"layer": tid, "frame": 14})).unwrap(), 1);
    assert_eq!(e.doc.layer(tid).unwrap().cells.iter().map(|c| c.strokes.len()).collect::<Vec<_>>(), vec![1, 0]);
}

/// التايم لابس: الخطوط بترتيب رسمها، والكشف الجزئي يعرض أقل، وما يغيّر الملف.
#[test]
fn timelapse_reveal() {
    let mut e = Engine::new(Document::new("t", 100, 100, 24, 1));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 10.0, 10.0, 90.0, 10.0, 0xFF000000, 3.0), sline(0, 10.0, 50.0, 90.0, 50.0, 0xFF000000, 3.0), sline(0, 10.0, 90.0, 90.0, 90.0, 0xFF000000, 3.0)] }).unwrap();
    let ids: Vec<u64> = serde_json::from_value(e.call("timelapse_steps", &json!({"frame": 0})).unwrap()).unwrap();
    assert_eq!(ids.len(), 3); assert!(ids.windows(2).all(|w| w[0] < w[1]));
    let full = e.draw_list(0.0, None);
    e.call("set_reveal", &json!({"max": ids[0]})).unwrap();
    let part = e.draw_list(0.0, None);
    assert!(part[0] < full[0], "{} {}", part[0], full[0]);
    e.call("set_reveal", &json!({})).unwrap();
    assert_eq!(e.draw_list(0.0, None), full);
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 3);
}

/// أكثر من أب بأوزان: الطبقة تمشي بنص حركة العظمة إذا وزنها النص، والتراجع يلغي الربط.
#[test]
fn weighted_parents_blend_bones() {
    let mut e = engine();
    e.exec(Command::AddBone { bone: bone(0, None, 0., 0., 0., 50.) }).unwrap();
    e.exec(Command::AddBone { bone: bone(0, None, 200., 0., 0., 50.) }).unwrap();
    let (a, b) = (e.doc.bones[0].id, e.doc.bones[1].id);
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 100.0, 100.0, 110.0, 100.0, 0xFF000000, 3.0)] }).unwrap();
    e.exec(Command::SetKey { target: Target::Bone(a), channel: Channel::X, frame: 10.0, value: 100.0, interp: Interp::Linear }).unwrap();
    e.call("set_parents", &json!({"layer": 1, "parents": [[a, 1.0], [b, 1.0]]})).unwrap();
    let ctx = render::frame_ctx(&e.doc, 10.0);
    let l = &e.doc.layers[0];
    let p = render::posed_points(&e.doc, &ctx, l, &l.cells[0].strokes[0]);
    assert!((p[0].0 - 150.0).abs() < 0.5 && (p[0].1 - 100.0).abs() < 0.5, "{:?}", p[0]);
    e.call("set_parents", &json!({"layer": 1, "parents": [[a, 3.0], [b, 1.0]]})).unwrap();
    let ctx = render::frame_ctx(&e.doc, 10.0);
    let l = &e.doc.layers[0];
    let p = render::posed_points(&e.doc, &ctx, l, &l.cells[0].strokes[0]);
    assert!((p[0].0 - 175.0).abs() < 0.5, "{:?}", p[0]);
    assert!(e.call("set_parents", &json!({"layer": 1, "parents": [[9999, 1.0]]})).is_err());
    e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap();
    assert!(e.doc.layers[0].parents.is_empty());
}

/// الكاميرا ثلاثية الأبعاد: الطبقة البعيدة تصغر، والكاميرا تتقرب فتكبر، والي ورا الكاميرا ما تنرسم.
#[test]
fn camera_3d_perspective() {
    use risha_core::fx::{focal, view_matrix_3d};
    let doc = Document::new("t", 1000, 500, 24, 24);
    let f = focal(&doc);
    let far = view_matrix_3d(&doc, [0.0, 0.0, 1.0, 0.0], 0.0, 1.0, f).unwrap();
    // على عمق F: نص الحجم، فنقطة تبعد 100 عن المركز تصير 50
    let (x, _) = far.apply(600.0, 250.0); assert!((x - 550.0).abs() < 0.01, "{x}");
    let near = view_matrix_3d(&doc, [0.0, 0.0, 1.0, 0.0], f * 0.5, 1.0, 0.0).unwrap();
    let (x, _) = near.apply(600.0, 250.0); assert!((x - 700.0).abs() < 0.01, "{x}");
    // تحريك الكاميرا يمين 100: القريب يتزحلق 100، البعيد (عمق F) يتزحلق 50 — يعني عمق حقيقي
    let a = view_matrix_3d(&doc, [100.0, 0.0, 1.0, 0.0], 0.0, 1.0, f).unwrap().apply(500.0, 250.0).0;
    assert!((a - 450.0).abs() < 0.01, "{a}");
    let mut e = Engine::new(Document::new("t", 1000, 500, 24, 24));
    e.exec(Command::AddStrokes { layer: 1, frame: 0, strokes: vec![sline(0, 400.0, 250.0, 600.0, 250.0, 0xFF000000, 6.0)] }).unwrap();
    e.call("set_z3d", &json!({"layer": 1, "z": 300})).unwrap();
    assert!(e.draw_list(0.0, None)[0] >= 1.0);
    e.exec(Command::SetKey { target: Target::Camera, channel: Channel::Z, frame: 0.0, value: f + 400.0, interp: Interp::Linear }).unwrap();
    assert_eq!(e.draw_list(0.0, None)[0], 0.0, "ورا الكاميرا");
}

/// ملف حركة BVH صغير: ذراع تلف 90° حول Z فطرفها يصعد لفوك؛ نتأكد العظام والمفاتيح والهيكل يتبعون.
#[test]
fn bvh_motion_import() {
    let src = "HIERARCHY
ROOT Hips
{
  OFFSET 0 0 0
  CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation
  JOINT Spine
  {
    OFFSET 0 10 0
    CHANNELS 3 Zrotation Xrotation Yrotation
    JOINT Head
    {
      OFFSET 0 10 0
      CHANNELS 3 Zrotation Xrotation Yrotation
      End Site
      {
        OFFSET 0 5 0
      }
    }
    JOINT RightArm
    {
      OFFSET 0 8 0
      CHANNELS 3 Zrotation Xrotation Yrotation
      End Site
      {
        OFFSET 10 0 0
      }
    }
  }
}
MOTION
Frames: 2
Frame Time: 0.5
0 0 0 0 0 0  0 0 0  0 0 0  0 0 0
0 0 0 0 0 0  0 0 0  0 0 0  90 0 0
";
    let (bytes, fmt, notes) = risha_core::import::import_any("رقص.bvh", src.as_bytes()).unwrap();
    assert!(fmt.starts_with("BVH"), "{fmt}");
    let e = Engine::from_bytes(&bytes).unwrap().0;
    assert_eq!(e.doc.bones.len(), 4, "{notes:?}");
    assert_eq!(e.doc.frames, 24);
    let l = &e.doc.layers[0];
    let arm = e.doc.bones.iter().find(|b| b.name == "RightArm").unwrap().id;
    // خط الذراع: الي كل نقاطه على عظمة الذراع
    let s = l.cells[0].strokes.iter().find(|s| s.skin.as_ref().map_or(false, |w| w.iter().all(|w| w.b0 == arm))).expect("خط الذراع");
    let p0 = render::posed_points(&e.doc, &render::frame_ctx(&e.doc, 0.0), l, s);
    let p1 = render::posed_points(&e.doc, &render::frame_ctx(&e.doc, 12.0), l, s);
    // بالبداية الطرف يمين المفصل بنفس الارتفاع، وبالإطار 12 صار فوك المفصل
    assert!((p0[1].1 - p0[0].1).abs() < 1.0 && p0[1].0 > p0[0].0 + 20.0, "{p0:?}");
    assert!((p1[1].0 - p1[0].0).abs() < 1.0 && p1[1].1 < p1[0].1 - 20.0, "{p1:?}");
    assert!(risha_core::import::import_any("x.bvh", b"HIERARCHY\nROOT a {").is_err());
}

/// زر «عصي لكل العظام»: عصا لكل عظمة بثلاث أقسام، ولف المقبض يدوّر العظمة نفسها حيّاً، والإفلات بالتحريك يسجّل مفتاح.
#[test]
fn bone_sticks_for_every_bone_rotate_their_bone() {
    let mut e = engine();
    let (i1, i2, i3) = (e.doc.alloc(), e.doc.alloc(), e.doc.alloc());
    let mut head = bone(i1, None, 100.0, 100.0, 0.0, 50.0); head.name = "Head".into();
    let mut arm = bone(i2, None, 200.0, 100.0, 0.0, 50.0); arm.name = "Arm_L".into();
    let mut leg = bone(i3, None, 300.0, 100.0, 0.0, 50.0); leg.name = "LegR".into();
    e.doc.bones = vec![head, arm, leg];
    let r = e.call("generate_bone_sticks", &json!({})).unwrap();
    assert_eq!(r["added"], 3);
    let secs: Vec<f32> = e.doc.controllers.iter().map(|c| c.ui[0]).collect();
    assert_eq!(secs, vec![0.0, 1.0, 2.0], "الرأس بالقسم الأول، الذراع بالثاني، الرجل بالثالث");
    // مرة ثانية ما يكرر
    assert_eq!(e.call("generate_bone_sticks", &json!({})).unwrap()["added"], 0);
    // لف مقبض عصا الذراع لـ90° (للأسفل): العظمة تدور 90° بالعرض الحي
    let cid = e.doc.controllers[1].id;
    e.call("controller_drag", &json!({"id": cid, "x": 0.0, "y": 1.0})).unwrap();
    let p = risha_core::anim::evaluate(&e.doc, 0.0);
    let bi = e.doc.bone_index(i2).unwrap();
    assert!((p.locals[bi].rot - std::f32::consts::FRAC_PI_2).abs() < 1e-3, "دوران {}", p.locals[bi].rot);
    // الإفلات بوضع التحريك يسجّل مفتاح بالإطار 10، والإطار 0 يبقى بدون دوران
    e.call("controller_release", &json!({"id": cid, "x": 0.0, "y": 1.0, "key": true, "frame": 10})).unwrap();
    let p10 = risha_core::anim::evaluate(&e.doc, 10.0);
    let p0 = risha_core::anim::evaluate(&e.doc, 0.0);
    assert!((p10.locals[bi].rot - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    assert!(p0.locals[bi].rot.abs() < 1e-3);
    assert_eq!(e.call("remove_bone_sticks", &json!({})).unwrap()["removed"], 3);
    assert!(e.doc.controllers.is_empty());
}

/// قسم «حذف وإضافة إطار»: إضافة إطار بس إذا مو موجود، وحذف كل الإطارات بخطوة وحدة ويرجع بتراجع واحد.
#[test]
fn add_frame_if_missing_and_clear_all_frames_undo() {
    let mut e = engine();
    let l = first_layer(&e);
    assert_eq!(e.call("add_frame_if_missing", &json!({"layer": l, "frame": 5})).unwrap()["added"], true);
    assert_eq!(e.call("add_frame_if_missing", &json!({"layer": l, "frame": 5})).unwrap()["added"], false, "موجود: ما يتكرر");
    e.call("add_frame_if_missing", &json!({"layer": l, "frame": 9})).unwrap();
    let b = e.doc.alloc();
    e.doc.bones.push(bone(b, None, 10.0, 10.0, 0.0, 30.0));
    e.call("set_key", &json!({"target": {"bone": b}, "channel": "rot", "frame": 3, "value": 0.5})).ok();
    let cells_before = e.doc.layers[0].cells.len();
    assert_eq!(cells_before, 3);
    // مشهد طويل (1200 إطار): الحذف يرجّعه إطار واحد
    e.call("insert_frame", &json!({"frame": 47, "count": 1152})).unwrap();
    assert_eq!(e.doc.frames, 1200);
    let r = e.call("clear_all_frames", &json!({})).unwrap();
    assert_eq!(r["cells"], 2);
    assert_eq!(e.doc.frames, 1);
    assert_eq!(e.doc.layers[0].cells.len(), 1);
    assert!(e.doc.tracks.is_empty());
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers[0].cells.len(), 3, "التراجع يرجع كل الإطارات");
    assert_eq!(e.doc.frames, 1200);
}

/// زر + وزر −: + يضيف إطار بعد الحالي ويأخر الي بعده، − يحذف الإطار الحالي ويقدّم الي بعده.
#[test]
fn plus_minus_frame_buttons() {
    let mut e = engine();
    let l = first_layer(&e);
    let frames = e.doc.frames;
    let b = e.doc.alloc();
    e.doc.bones.push(bone(b, None, 10.0, 10.0, 0.0, 30.0));
    e.doc.tracks.push(Track { target: Target::Bone(b), channel: Channel::Rot, keys: vec![
        Key { frame: 0.0, value: 0.0, interp: Interp::Linear }, Key { frame: 5.0, value: 1.0, interp: Interp::Linear }, Key { frame: 10.0, value: 2.0, interp: Interp::Linear }] });
    e.call("add_frame_if_missing", &json!({"layer": l, "frame": 10})).unwrap();
    e.call("insert_frame", &json!({"frame": 3})).unwrap();
    assert_eq!(e.doc.frames, frames + 1);
    let ks: Vec<f32> = e.doc.tracks[0].keys.iter().map(|k| k.frame).collect();
    assert_eq!(ks, vec![0.0, 6.0, 11.0]);
    assert!(e.doc.layers[0].cells.iter().any(|c| c.frame == 11));
    e.call("delete_frame", &json!({"frame": 6})).unwrap();
    let ks: Vec<f32> = e.doc.tracks[0].keys.iter().map(|k| k.frame).collect();
    assert_eq!(ks, vec![0.0, 10.0], "مفتاح الإطار المحذوف راح والي بعده تقدم");
    assert_eq!(e.doc.frames, frames);
    assert!(e.doc.layers[0].cells.iter().any(|c| c.frame == 10));
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.frames, frames + 1);
}

/// ملف مضرور بخفيف (قناع أو أب مفقود، مفاتيح مو مرتبة، مقاس خيالي) ينفتح متصلّح مو ينرفض ولا يعلّق.
#[test]
fn a_slightly_damaged_project_is_healed_on_open() {
    let mut d = Document::new("x", 320, 240, 24, 24);
    let id = d.alloc(); let mut b = Bone::new(id, "عظمة", Some(777), 0.0, 0.0, 0.0, 20.0); b.locked = false; d.bones.push(b);
    d.layers[0].clip = Some(999); d.layers[0].bone = Some(888);
    d.height = u32::MAX; d.frames = u32::MAX;
    let key = |f: f32| Key { frame: f, value: 1.0, interp: Interp::Linear };
    d.tracks.push(Track { target: Target::Bone(id), channel: Channel::X, keys: vec![key(9.0), key(2.0)] });
    let l = io::decode(&io::encode(&d, &Default::default(), "t").unwrap()).unwrap();
    assert_eq!((l.doc.height, l.doc.bones[0].parent, l.doc.layers[0].clip, l.doc.layers[0].bone), (16384, None, None, None));
    assert_eq!(l.doc.tracks[0].keys[0].frame, 2.0);
    assert_eq!(l.warnings.len(), 5, "{:?}", l.warnings);
    // حلقة: أ أبوها ب، وب أبوها أ
    let mut d = Document::new("y", 320, 240, 24, 24);
    let (a, b) = (d.alloc(), d.alloc());
    d.bones.push(Bone::new(a, "أ", Some(b), 0.0, 0.0, 0.0, 20.0)); d.bones.push(Bone::new(b, "ب", Some(a), 0.0, 0.0, 0.0, 20.0));
    let l = io::decode(&io::encode(&d, &Default::default(), "t").unwrap()).unwrap();
    assert_eq!((l.doc.bones[0].parent, l.doc.bones[1].parent), (None, Some(a)));
}

/// رقم خيالي من وكيل أو ملف ينرفض برسالة، ما يحجز ذاكرة الجهاز ولا يعلّق.
#[test]
fn absurd_numbers_are_refused_not_executed() {
    let mut e = Engine::new(Document::new("x", 320, 240, 24, 24));
    for (m, a) in [("add_steps", json!({"from": 0, "to": 1e30})), ("steps", json!({"to": 1e12})), ("weight_smooth", json!({"layer": 1, "iterations": 4294967295u64})), ("apply_preset", json!({"name": "walk", "from": 0, "to": -1e30}))] {
        assert!(e.call(m, &a).unwrap_err().contains("كبيرة كلش"), "{m}");
    }
}
