//! النقل الحي: قائمة رسم الشخصية وحدها، وحدودها، وتتبع كل حركة عظمة.
use risha_core::{model::*, render, Engine};
use serde_json::{json, Value};
use std::collections::HashSet;

fn rect(id: Id, r: [f32; 4], c: u32) -> Stroke {
    let points: Vec<Pt> = [(r[0], r[1]), (r[2], r[1]), (r[2], r[3]), (r[0], r[3])].iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect();
    serde_json::from_value(json!({"id": id, "color": c, "width": 2.0, "brush": "marker", "opacity": 1.0, "points": points, "fill": c, "closed": true})).unwrap()
}
/// إنسان بعظامه، ووراه سما ما مربوطة بشي.
fn scene() -> Engine {
    let mut d = Document::new("p", 800, 800, 24, 72); d.layers.clear();
    let mut add = |n: &str, r: [f32; 4], c: u32| { let (l, s) = (d.alloc(), d.alloc()); let mut y = Layer::new_draw(l, n); y.cells[0].strokes.push(rect(s, r, c)); d.layers.push(y); };
    for (n, r, c) in [("RightArm", [320., 260., 350., 420.], 0xFF804020u32), ("RightLeg", [360., 420., 390., 620.], 0xFF203080), ("Body", [350., 250., 450., 430.], 0xFF30A050), ("LeftLeg", [410., 420., 440., 620.], 0xFF203080), ("LeftArm", [450., 260., 480., 420.], 0xFF804020), ("Head", [340., 100., 460., 240.], 0xFFFFCC99)] { add(n, r, c); }
    let mut e = Engine::new(d);
    e.call("auto_build_skeleton", &json!({})).unwrap();
    let (l, s) = (e.doc.alloc(), e.doc.alloc());
    let mut sky = Layer::new_draw(l, "Sky"); sky.cells[0].strokes.push(rect(s, [0., 0., 800., 800.], 0xFF88CCFF)); e.doc.layers.insert(0, sky);
    e
}
fn cast(e: &mut Engine) -> (HashSet<Id>, [f32; 4]) {
    let v: Value = e.call("stage_cast", &json!({"frame": 0.0})).unwrap();
    (serde_json::from_value(v["layers"].clone()).unwrap(), serde_json::from_value(v["bounds"].clone()).unwrap())
}

#[test]
fn only_the_character_is_listed_and_the_bounds_are_exact() {
    let mut e = scene();
    let sky = e.doc.layers[0].id;
    let (ids, b) = cast(&mut e);
    assert!(!ids.contains(&sky) && ids.len() == 6, "{ids:?}");
    // خط بعرض 2 يزيد بكسل من كل جهة
    for (a, want) in b.iter().zip([320.0, 100.0, 480.0, 620.0]) { assert!((a - want).abs() < 2.5, "{b:?}"); }
}

#[test]
fn every_bone_change_reaches_the_copies_and_the_scene_camera_does_not() {
    let mut e = scene();
    let (ids, _) = cast(&mut e);
    let before = render::draw_cast(&e.doc, 0.0, &ids);
    let full = render::draw_list(&e.doc, 0.0, None);
    e.call("exec", &json!({"op": "set_key", "target": {"type": "camera"}, "channel": "sx", "frame": 0.0, "value": 2.0})).unwrap();
    assert_ne!(render::draw_list(&e.doc, 0.0, None), full, "كاميرا المشهد لازم تأثر على المشهد نفسه");
    assert_eq!(render::draw_cast(&e.doc, 0.0, &ids), before, "وما تأثر على النقل الحي");
    for b in e.doc.bones.iter().map(|b| b.id).collect::<Vec<_>>() {
        let was = render::draw_cast(&e.doc, 0.0, &ids);
        e.call("exec", &json!({"op": "set_key", "target": {"type": "bone", "id": b}, "channel": "rot", "frame": 0.0, "value": 25.0})).unwrap();
        let now = render::draw_cast(&e.doc, 0.0, &ids);
        let polys = |v: &[f32]| { let (mut i, mut n) = (1, 0); while i < v.len() { if v[i] == render::ITEM_POLY { n += 1; i += 8 + v[i + 7] as usize * 2 } else { i += 4 } } n };
        assert_eq!(polys(&was), polys(&now), "ولا رسمة تختفي");
        if e.doc.layers.iter().any(|l| l.bone == Some(b)) { assert_ne!(was, now, "العظمة {b} ما وصلت"); }
    }
    assert!(render::list_bounds(&render::draw_cast(&e.doc, 0.0, &ids)).is_some());
}
