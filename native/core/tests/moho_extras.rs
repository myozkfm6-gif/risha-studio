use risha_core::command::Command;
use risha_core::model::*;
use risha_core::Engine;
use serde_json::json;

fn doc() -> Engine { Engine::new(Document::new("t", 400, 300, 24, 48)) }
fn stroke(e: &mut Engine, closed: bool, fill: Option<u32>, pts: &[(f32, f32)]) -> u64 {
    let layer = e.doc.layers.last().unwrap().id;
    let p: Vec<_> = pts.iter().map(|&(x, y)| json!({"x": x, "y": y, "p": 1.0})).collect();
    let s: Stroke = serde_json::from_value(json!({"id": 0, "color": 0xFF000000u32, "width": 3.0, "brush": "pen", "opacity": 1.0, "points": p, "closed": closed, "fill": fill})).unwrap();
    e.exec(Command::AddStrokes { layer, frame: 0, strokes: vec![s] }).unwrap();
    e.doc.layers.last().unwrap().cells[0].strokes.last().unwrap().id
}
fn cell(e: &Engine) -> &Vec<Stroke> { &e.doc.layers.last().unwrap().cells[0].strokes }

#[test]
fn hide_edge_keeps_fill() {
    let mut e = doc();
    let layer = e.doc.layers.last().unwrap().id;
    stroke(&mut e, true, Some(0xFFFF0000), &[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)]);
    e.call("hide_edge", &json!({"layer": layer, "frame": 0, "x": 50, "y": 0, "r": 10})).unwrap();
    let v = cell(&e);
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].width, v[0].points.len()), (0.0, 5));
    assert!(v[1].points.iter().all(|p| !(p.x == 50.0 && p.y == 0.0)) && v[1].fill.is_none() && v[1].points.len() == 4);
}

#[test]
fn join_along_sketch_simplify() {
    let mut e = doc();
    let layer = e.doc.layers.last().unwrap().id;
    let a = stroke(&mut e, false, None, &[(0.0, 0.0), (50.0, 0.0)]);
    let b = stroke(&mut e, false, None, &[(100.0, 40.0), (51.0, 1.0)]);
    e.call("join_strokes", &json!({"layer": layer, "frame": 0, "ids": [a, b]})).unwrap();
    assert_eq!(cell(&e).len(), 1);
    assert_eq!(cell(&e)[0].points.last().map(|p| (p.x, p.y)), Some((100.0, 40.0)));
    let path = cell(&e)[0].id;
    let dot = stroke(&mut e, true, Some(0xFF00FF00), &[(200.0, 200.0), (204.0, 200.0), (202.0, 204.0)]);
    let r = e.call("along_path", &json!({"layer": layer, "frame": 0, "ids": [path, dot], "count": 5})).unwrap();
    assert_eq!(r["count"], 5);
    assert_eq!(cell(&e).len(), 5);
    let one = cell(&e)[0].id;
    e.call("sketch_lines", &json!({"layer": layer, "frame": 0, "ids": [one]})).unwrap();
    assert_eq!(cell(&e).len(), 7);
    let long: Vec<(f32, f32)> = (0..50).map(|i| (i as f32, 150.0)).collect();
    let l = stroke(&mut e, false, None, &long);
    let r = e.call("simplify_lines", &json!({"layer": layer, "frame": 0, "ids": [l]})).unwrap();
    assert!(r["count"].as_u64().unwrap() > 40);
}

#[test]
fn layer_flags_comps_motor_cycle() {
    let mut e = doc();
    let layer = e.doc.layers.last().unwrap().id;
    stroke(&mut e, false, None, &[(0.0, 0.0), (50.0, 0.0)]);
    let bone = e.call("add_bone_world", &json!({"x0": 100, "y0": 100, "x1": 160, "y1": 100}));
    let bone = match bone { Ok(v) => v["id"].as_u64().or(v.as_u64()), Err(_) => None }.or_else(|| e.doc.bones.first().map(|b| b.id));
    let bone = bone.expect("bone");
    e.call("bind_layer", &json!({"layer": layer})).unwrap();
    e.call("motor", &json!({"bone": bone, "turns": 1})).unwrap();
    let at = |e: &Engine, f: f32| e.draw_list(f, None);
    let (now, early) = (at(&e, 12.0), at(&e, 6.0));
    assert_ne!(now, early);
    e.call("layer_flag_set", &json!({"layer": layer, "offset": 6})).unwrap();
    assert_eq!(at(&e, 12.0), early, "التأخير: الإطار 12 يطلع مثل 6");
    e.call("comp_save", &json!({"name": "a"})).unwrap();
    e.doc.layers.last_mut().unwrap().visible = false;
    e.call("comp_apply", &json!({"index": 0})).unwrap();
    assert!(e.doc.layers.last().unwrap().visible);
    let r = e.call("sound_drive", &json!({"bone": bone, "channel": "rot", "amps": [0, 1, 1], "amount": 0.5})).unwrap();
    assert_eq!(r["keys"], 3);
    e.call("bone_flag_set", &json!({"bone": bone, "shy": true})).unwrap();
    let v = e.call("bone_view", &json!({"frame": 0})).unwrap();
    assert!(v["control"].as_array().unwrap().iter().all(|i| i.as_u64() != Some(bone)));
}

#[test]
fn erase_only_relative_camera_toon_noik() {
    let mut e = doc();
    let layer = e.doc.layers.last().unwrap().id;
    let a = stroke(&mut e, false, None, &(0..=20).map(|i| (i as f32 * 5.0, 50.0)).collect::<Vec<_>>());
    stroke(&mut e, false, None, &(0..=20).map(|i| (i as f32 * 5.0, 52.0)).collect::<Vec<_>>());
    e.call("erase", &json!({"layer": layer, "frame": 0, "x": 50, "y": 51, "r": 10, "only": [a]})).unwrap();
    assert_eq!(cell(&e).len(), 3, "انقص المحدد بس لنصين");

    // الكاميرا
    let before = e.draw_list(0.0, None);
    e.doc.camera = serde_json::from_value(json!({"x": 250.0, "y": 200.0, "zoom": 2.0, "rot": 0.0})).unwrap();
    assert_ne!(e.draw_list(0.0, None), before, "الكاميرا تأثر");
    e.call("layer_flag_set", &json!({"layer": layer, "no_camera": true})).unwrap();
    assert_eq!(e.draw_list(0.0, None), before, "الطبقة ثابتة");

    // تكرار نسبي
    let mut d = Document::new("c", 400, 300, 24, 48);
    d.bones.push(serde_json::from_value(json!({"id": 900, "name": "b", "parent": null, "x": 10.0, "y": 10.0, "rot": 0.0, "sx": 1.0, "sy": 1.0, "length": 50.0})).unwrap());
    d.tracks.push(serde_json::from_value(json!({"target": {"kind": "bone", "id": 900}, "channel": "x", "keys": [{"frame": 0.0, "value": 10.0, "interp": "linear"}, {"frame": 10.0, "value": 30.0, "interp": "linear"}]})).unwrap_or_else(|_| Track { target: Target::Bone(900), channel: Channel::X, keys: vec![Key { frame: 0.0, value: 10.0, interp: Interp::Linear }, Key { frame: 10.0, value: 30.0, interp: Interp::Linear }] }));
    d.cycles.push(Target::Bone(900));
    let x = |d: &Document, f: f32| risha_core::anim::evaluate(d, f).locals[0].x;
    let plain = x(&d, 25.0);
    risha_core::moho_extras::set_relative(&mut d, Target::Bone(900), true);
    assert!((x(&d, 25.0) - plain - 40.0).abs() < 0.01, "دورتين × 20: {} {}", x(&d, 25.0), plain);

    // كرتون
    let img = risha_core::raster::Rgba { w: 16, h: 16, px: (0..256).flat_map(|i| { let v = if i % 16 < 8 { 40 + (i % 3) as u8 } else { 200 + (i % 3) as u8 }; [v, v, v, 255] }).collect() };
    let t = risha_core::moho_extras::toon(&img, 4, 0.8);
    assert_eq!(t.px.len(), img.px.len());
    assert!(t.px[8 * 16 * 4 + 7 * 4] < 60, "خط على الحافة");
    assert_eq!(t.px[3 * 4], t.px[2 * 4], "المساحة المسطحة تتوحد");
}
