//! لفّة 360: من رسمة أمام وجنب.
use risha_core::model::*;
use risha_core::{anim, turnaround, Engine};
use serde_json::{json, Value};

fn scene() -> (Engine, Value) {
    let mut e = Engine::new(Document::new("t", 1200, 900, 24, 24));
    e.call("exec", &json!({"op": "add_layer", "name": "جنب", "index": null})).unwrap();
    let ids: Vec<Id> = e.doc.layers.iter().map(|l| l.id).collect();
    let v: Value = serde_json::from_str(include_str!("turnaround.json")).unwrap();
    for i in 0..2 { e.call("exec", &json!({"op": "add_strokes", "layer": ids[i], "frame": 0, "strokes": v[i]})).unwrap(); }
    let r = e.call("turn_make", &json!({"front": [ids[0]], "side": [ids[1]]})).unwrap(); (e, r)
}
fn at(e: &mut Engine, r: &Value, deg: f32) -> Vec<(String, f32, f32, f32, f32)> {
    e.call("exec", &json!({"op": "set_key", "target": {"type": "controller", "id": r["controller"]}, "channel": "x", "frame": 0, "value": deg / 180.0})).unwrap();
    let pose = anim::evaluate(&e.doc, 0.0);
    e.doc.layers.iter().enumerate().filter(|(_, l)| l.visible).map(|(i, l)| { let s = &l.cells[0].strokes[0]; let o = pose.stroke_off.get(&s.id);
        let xs: Vec<f32> = s.points.iter().enumerate().map(|(k, p)| p.x + o.and_then(|o| o.get(k)).map_or(0.0, |o| o[0])).collect();
        (format!("{:x}", s.fill.unwrap_or(0)), xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max), pose.layer_opacity[i], i as f32 + pose.layer_z[i]) }).collect()
}

#[test]
fn turns_like_a_solid_body() {
    let (mut e, r) = scene(); assert_eq!(r["matched"], 13); assert_eq!(r["guessed"], 0);
    let w = |v: &(String, f32, f32, f32, f32)| v.2 - v.1;
    let body = |v: &[(String, f32, f32, f32, f32)]| v.iter().filter(|x| x.0 == "ff2e8bd6").cloned().max_by(|a, b| w(a).total_cmp(&w(b))).unwrap();
    let (f, q, s, b) = (at(&mut e, &r, 0.0), at(&mut e, &r, 45.0), at(&mut e, &r, 90.0), at(&mut e, &r, 180.0));
    assert!((w(&body(&f)) - 150.0).abs() < 2.0 && (w(&body(&s)) - 116.0).abs() < 2.0, "العرض من الأمام والعمق من الجنب");
    assert!(w(&body(&q)) > 120.0 && w(&body(&q)) < 148.0, "وبينهم متدرج: {}", w(&body(&q)));
    let white = |v: &[(String, f32, f32, f32, f32)]| v.iter().filter(|x| x.0 == "ffffffff" && x.3 > 0.5).count();
    assert_eq!((white(&f), white(&q), white(&s), white(&b)), (2, 2, 1, 0), "العيون: ثنين، ثنين، وحدة، ولا وحدة من ورا");
    // من ورا: الشعر فوگ الوجه
    let z = |v: &[(String, f32, f32, f32, f32)], c: &str| v.iter().filter(|x| x.0 == c).max_by(|a, b| w(a).total_cmp(&w(b))).unwrap().4;
    assert!(z(&f, "fff2b98a") > z(&f, "ff6b3a1e") && z(&b, "fff2b98a") < z(&b, "ff6b3a1e"));
    // اليسار مراية اليمين
    let l = at(&mut e, &r, -90.0); let (a, c) = (body(&s), body(&l)); assert!((a.1 - 400.0 + c.2 - 400.0).abs() < 1.5);
}

#[test]
fn spin_never_jumps_and_undo_restores() {
    let (mut e, r) = scene(); let c = r["controller"].as_u64().unwrap();
    e.call("turn_spin", &json!({"id": c, "frame": 0, "secs": 3})).unwrap(); assert_eq!(e.doc.frames, 73);
    let sig = |e: &Engine, f: f32| -> Vec<(f32, f32)> { let p = anim::evaluate(&e.doc, f); e.doc.layers.iter().filter(|l| l.visible && l.cells[0].strokes[0].fill == Some(0xFF2E8BD6)).flat_map(|l| { let s = &l.cells[0].strokes[0]; let o = p.stroke_off.get(&s.id).cloned().unwrap_or_default();
        [s.points.iter().enumerate().map(|(k, p)| p.x + o.get(k).map_or(0.0, |o| o[0])).fold(f32::MAX, f32::min), s.points.iter().enumerate().map(|(k, p)| p.x + o.get(k).map_or(0.0, |o| o[0])).fold(f32::MIN, f32::max)] }).map(|x| (x, 0.0)).collect() };
    let mut last = sig(&e, 0.0); let first = last.clone(); let mut worst = 0.0f32;
    for i in 1..=288 { let n = sig(&e, i as f32 / 4.0); worst = worst.max(n.iter().zip(&last).map(|(a, b)| (a.0 - b.0).abs()).fold(0.0, f32::max)); last = n; }
    assert!(worst < 5.0, "أكبر قفزة بربع إطار {worst}");
    assert!(first.iter().zip(&last).all(|(a, b)| (a.0 - b.0).abs() < 0.5), "ترجع لنفس الوقفة");
    for _ in 0..2 { e.call("undo", &json!({})).unwrap(); } assert_eq!(e.doc.layers.len(), 2); assert!(e.doc.layers.iter().all(|l| l.visible));
    let ids: Vec<Id> = e.doc.layers.iter().map(|l| l.id).collect();
    assert!(turnaround::build(&mut e.doc, &ids[..1], &ids[..1], &[], false).is_err());
}

#[test]
fn view_names_have_real_angles() {
    use risha_core::control::yaw_of;
    assert_eq!([yaw_of("front"), yaw_of("right"), yaw_of("side_r"), yaw_of("side_l"), yaw_of("back_3q_l"), yaw_of("30deg")], [0.0, 90.0, 90.0, -90.0, -135.0, 30.0]);
}
