use risha_core::model::*;
use risha_core::{more, render, Engine};
use serde_json::{json, Value};

fn line(id: Id, pts: &[(f32, f32)], width: f32, fill: Option<u32>) -> Stroke {
    Stroke { id, color: 0xFF000000, width, brush: Brush::Pen, opacity: 1.0, points: pts.iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect(), fill, closed: fill.is_some(), skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}
const SQ: [(f32, f32); 4] = [(100.0, 100.0), (200.0, 100.0), (200.0, 200.0), (100.0, 200.0)];

fn engine(strokes: Vec<Stroke>) -> (Engine, Id) {
    let mut d = Document::new("t", 640, 480, 24, 48);
    let lid = d.layers[0].id;
    d.next_id = 1000;
    d.layers[0].cells[0].strokes = strokes;
    (Engine::new(d), lid)
}
fn draw(e: &Engine, f: f32) -> Vec<f32> { render::draw_list(&e.doc, f, None) }
fn ok(e: &mut Engine, m: &str, a: Value) -> Value { e.call(m, &a).unwrap_or_else(|x| panic!("{m}: {x}")) }
fn cell(e: &Engine, l: Id) -> &[Stroke] { &e.doc.layer(l).unwrap().cells[0].strokes }

#[test]
fn drawing_features() {
    let (mut e, l) = engine(vec![line(1, &SQ, 6.0, Some(0xFFFF0000))]);
    let plain = draw(&e, 0.0);
    ok(&mut e, "line_gradient", json!({"ids": [1], "colors": [0xFFFF0000u32, 0xFF0000FFu32]}));
    assert!(draw(&e, 0.0).len() > plain.len(), "الخط ينقسم لقطع ملونة");
    ok(&mut e, "line_gradient", json!({"ids": [1], "colors": []}));
    assert_eq!(draw(&e, 0.0), plain, "شيل التدرج يرجعها مثل ما كانت");

    let n = e.doc.layers.len();
    ok(&mut e, "split_line_color", json!({"layer": l}));
    assert_eq!(e.doc.layers.len(), n + 1);
    assert!(cell(&e, l).iter().all(|s| s.width == 0.0 && s.fill.is_some()));
    assert!(e.doc.layers[1].cells[0].strokes.iter().all(|s| s.width > 0.0 && s.fill.is_none()));
    ok(&mut e, "undo", json!({}));
    assert_eq!(e.doc.layers.len(), n);

    let r = ok(&mut e, "clip_layer_new", json!({"layer": l, "kind": "shadow"}));
    assert_eq!(e.doc.layer(r["layer"].as_u64().unwrap()).unwrap().clip, Some(l));
}

#[test]
fn weld_and_trim() {
    // أربع خطوط متقاطعة مثل #
    let (mut e, l) = engine(vec![
        line(1, &[(80.0, 100.0), (220.0, 100.0)], 4.0, None),
        line(2, &[(200.0, 80.0), (200.0, 220.0)], 4.0, None),
        line(3, &[(220.0, 200.0), (80.0, 200.0)], 4.0, None),
        line(4, &[(100.0, 220.0), (100.0, 80.0)], 4.0, None),
    ]);
    ok(&mut e, "weld_shape", json!({"layer": l, "frame": 0, "ids": [1, 2, 3, 4], "fill": 0xFF00FF00u32}));
    let s = cell(&e, l).iter().find(|s| s.fill.is_some()).unwrap();
    let (mut a, n) = (0.0, s.points.len());
    for i in 0..n { let (p, q) = (s.points[i], s.points[(i + 1) % n]); a += p.x * q.y - q.x * p.y; }
    assert!(((a / 2.0f32).abs() - 10_000.0).abs() < 50.0, "مساحة المربع {a}");
    ok(&mut e, "undo", json!({}));
    ok(&mut e, "trim_tails", json!({"layer": l, "frame": 0, "max": 30}));
    let first = &cell(&e, l)[0];
    assert!((first.points[0].x - 100.0).abs() < 0.5 && (first.points.last().unwrap().x - 200.0).abs() < 0.5);
}

#[test]
fn time_and_frames() {
    let (mut e, l) = engine(vec![line(1, &SQ, 4.0, Some(0xFFFF0000))]);
    ok(&mut e, "exec", json!({"op": "add_cell", "layer": l, "frame": 10, "copy": true}));
    for s in e.doc.layers[0].cells[1].strokes.iter_mut() { for p in s.points.iter_mut() { p.x += 200.0; } }
    let a = draw(&e, 5.0);
    ok(&mut e, "morph_set", json!({"layer": l}));
    assert_ne!(draw(&e, 5.0), a, "بالنص الشكل بين الرسمتين");
    assert_eq!(draw(&e, 0.0), { ok(&mut e, "morph_set", json!({"layer": l, "on": false})); draw(&e, 0.0) });

    ok(&mut e, "time_remap", json!({"keys": [[0, 0], [20, 10]]}));
    let mapped = draw(&e, 20.0);
    ok(&mut e, "time_remap", json!({"keys": []}));
    assert_eq!(mapped, draw(&e, 10.0), "إطار 20 يعرض إطار 10");

    ok(&mut e, "key_tag", json!({"frame": 4, "tag": 2}));
    assert_eq!(more::read(&e.doc).key_tags.get(&4), Some(&2));

    for f in 0..20 { ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "layer", "id": l}, "channel": "x", "frame": f, "value": f * 5, "interp": {"kind": "linear"}})); }
    let _ = &e;
}

#[test]
fn reduce_straight_keys() {
    let mut t = vec![Track { target: Target::Camera, channel: Channel::X, keys: (0..20).map(|f| Key { frame: f as f32, value: f as f32 * 3.0, interp: Interp::Linear }).collect() }];
    let n = more::reduce_keys(&mut t, 0.5);
    assert!(n >= 8, "{n}");
    for f in 0..20 { assert!((risha_core::anim::sample(&t[0].keys, f as f32, false).unwrap() - f as f32 * 3.0).abs() < 0.6); }
}

fn arm() -> (Engine, Id, Id, Id) {
    let (mut e, l) = engine(vec![line(1, &[(100.0, 240.0), (150.0, 235.0), (195.0, 240.0), (205.0, 240.0), (250.0, 235.0), (300.0, 240.0)], 20.0, None)]);
    let upper = e.doc.alloc();
    e.doc.bones.push(Bone::new(upper, "عضد يمين", None, 100.0, 240.0, 0.0, 100.0));
    let lower = e.doc.alloc();
    e.doc.bones.push(Bone::new(lower, "ساعد يمين", Some(upper), 100.0, 0.0, 0.0, 100.0));
    (e, l, upper, lower)
}

#[test]
fn rig_features() {
    let (mut e, l, upper, lower) = arm();
    ok(&mut e, "smooth_joint", json!({"layer": l, "bone": lower, "radius": 40}));
    let skin = cell(&e, l)[0].skin.as_ref().unwrap();
    assert!(skin[2].pairs().len() == 2, "يم المفصل عظمتين");

    ok(&mut e, "driver_set", json!({"src": upper, "dst": lower, "prop": 1, "ratio": 50}));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "rot", "frame": 10, "value": 1.0}));
    let y = render::frame_ctx(&e.doc, 10.0).pose.locals[1].y;
    assert!((y - 50.0).abs() < 0.5, "{y}");
    ok(&mut e, "driver_set", json!({"src": upper, "dst": lower, "prop": 1, "ratio": 0}));

}

#[test]
fn arc_flip_parent_ragdoll() {
    let (mut e, _, upper, _) = arm();
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "x", "frame": 0, "value": 100}));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "x", "frame": 10, "value": 300}));
    ok(&mut e, "arc_keys", json!({"bone": upper, "from": 0, "to": 10, "bulge": 1.0}));
    assert!((render::frame_ctx(&e.doc, 5.0).pose.locals[0].y - 240.0).abs() > 40.0, "مسار قوسي");

    let left = e.doc.alloc();
    e.doc.bones.push(Bone::new(left, "عضد يسار", None, 100.0, 100.0, 0.0, 100.0));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "rot", "frame": 20, "value": 0.7}));
    ok(&mut e, "flip_pose", json!({"frame": 20}));
    let p = render::frame_ctx(&e.doc, 20.0).pose;
    let i = e.doc.bone_index(left).unwrap();
    assert!((p.locals[i].rot + 0.7).abs() < 1e-3, "{}", p.locals[i].rot);

    // أبو جديد من إطار 24: العظمة تلحق أبوها الجديد
    ok(&mut e, "parent_key", json!({"bone": left, "parent": upper, "frame": 24}));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "x", "frame": 30, "value": 400}));
    let before = render::frame_ctx(&e.doc, 24.0).world[i].tx;
    let after = render::frame_ctx(&e.doc, 30.0).world[i].tx;
    assert!((after - before).abs() > 20.0, "{before} {after}");

    ok(&mut e, "ragdoll", json!({"bone": upper, "from": 30, "to": 45, "ground": 470}));
    let a = render::frame_ctx(&e.doc, 30.0).pose.locals[0].rot;
    let b = render::frame_ctx(&e.doc, 45.0).pose.locals[0].rot;
    assert!(b > a + 0.2, "تنسدل: {a} {b}");
}

#[test]
fn bounce_glue_blend() {
    let (mut e, _, upper, lower) = arm();
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "x", "frame": 0, "value": 100}));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "x", "frame": 5, "value": 300}));
    let still = render::frame_ctx(&e.doc, 5.0).pose.locals[1].x;
    ok(&mut e, "bounce_set", json!({"bone": lower}));
    assert!((render::frame_ctx(&e.doc, 5.0).pose.locals[1].x - still).abs() > 5.0);

    let (mut e, l) = engine(vec![line(1, &SQ, 4.0, Some(0xFFFF0000))]);
    let mut other = Layer::new_draw(50, "ثانية");
    other.cells[0].strokes = vec![line(2, &[(204.0, 100.0), (300.0, 100.0), (300.0, 200.0), (204.0, 200.0)], 4.0, Some(0xFF00FF00))];
    e.doc.layers.push(other);
    let a = draw(&e, 0.0);
    ok(&mut e, "glue_set", json!({"a": l, "b": 50, "radius": 12}));
    assert_ne!(draw(&e, 0.0), a);

    ok(&mut e, "blend_save", json!({"layer": l, "frame": 0, "name": "ابتسامة", "lift": 30}));
    let a = draw(&e, 5.0);
    ok(&mut e, "blend_key", json!({"index": 0, "frame": 5, "value": 1}));
    assert_ne!(draw(&e, 5.0), a);
}

#[test]
fn effects() {
    let (mut e, l) = engine(vec![line(1, &SQ, 4.0, Some(0xFFFF0000))]);
    let base = draw(&e, 3.0);
    for (set, unset) in [
        (("light_set", json!({"angle": -45, "strength": 0.5, "rim": 0.6})), ("light_set", json!({"on": false}))),
        (("contact_shadow", json!({"layer": l})), ("contact_shadow", json!({"layer": l, "on": false}))),
        (("wave_set", json!({"layer": l, "amp": 10})), ("wave_set", json!({"layer": l, "amp": 0}))),
        (("event_add", json!({"frame": 1, "x": 150, "y": 200})), ("event_add", json!({"frame": 1, "remove": true}))),
    ] {
        ok(&mut e, set.0, set.1);
        assert_ne!(draw(&e, 3.0), base, "{}", set.0);
        ok(&mut e, unset.0, unset.1);
        assert_eq!(draw(&e, 3.0), base, "{} يرجع", set.0);
    }
    e.doc.layers[0].z3d = 600.0;
    let far = draw(&e, 0.0);
    ok(&mut e, "fog_set", json!({"strength": 0.8}));
    assert_ne!(draw(&e, 0.0), far);
    ok(&mut e, "dof_set", json!({"focus": 0, "blur": 12}));
    assert!(draw(&e, 0.0).len() > far.len());
}

#[test]
fn smear_camera_saccade_character_abr() {
    let (mut e, l) = engine(vec![line(1, &SQ, 4.0, Some(0xFFFF0000))]);
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "layer", "id": l}, "channel": "x", "frame": 0, "value": 0}));
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "layer", "id": l}, "channel": "x", "frame": 4, "value": 320}));
    let a = draw(&e, 2.0);
    ok(&mut e, "smear_set", json!({"layer": l, "amount": 1}));
    assert_ne!(draw(&e, 2.0), a, "مطة وقت السرعة");

    ok(&mut e, "camera_follow", json!({"layer": l, "from": 0, "to": 4, "smooth": 0}));
    assert!(e.doc.tracks.iter().any(|t| t.target == Target::Camera));

    ok(&mut e, "random_character", json!({"seed": 5}));
    assert_eq!(e.doc.layers.len(), 9);
    assert!(draw(&e, 0.0).len() > 500);

    // ملف ABR صغير: إصدار 6.2 بعينة 8×8 غير مضغوطة
    let mut body = vec![0u8; 301];
    for v in [0u32, 0, 8, 8] { body.extend_from_slice(&v.to_be_bytes()); }
    body.extend_from_slice(&[0, 8, 0]);
    body.extend_from_slice(&[255u8; 64]);
    let mut abr = vec![0, 6, 0, 2];
    abr.extend_from_slice(b"8BIMsamp");
    let mut sample = (body.len() as u32).to_be_bytes().to_vec();
    sample.extend(body);
    while sample.len() % 4 != 0 { sample.push(0); }
    abr.extend_from_slice(&(sample.len() as u32).to_be_bytes());
    abr.extend(sample);
    let stamps = more::read_abr(&abr).unwrap();
    assert_eq!(stamps.len(), 1);
    assert!(stamps[0].pts.iter().all(|p| p[0].abs() <= 0.72 && p[1].abs() <= 0.72));
    assert!(more::read_abr(&[0, 1, 0, 0]).is_err());
}

#[test]
fn notes_states_arc() {
    let (mut e, l, upper, _) = arm();
    ok(&mut e, "layer_color", json!({"layer": l, "color": 0xFFFF0000u32}));
    ok(&mut e, "layer_note", json!({"layer": 0, "text": "مشهد المطبخ"}));
    ok(&mut e, "time_lock", json!({"on": true}));
    ok(&mut e, "state_set", json!({"name": "مشي", "from": 0, "to": 23, "looped": true, "next": ["قفز"]}));
    let m = more::read(&e.doc);
    assert!(m.locked_time && m.notes[&0] == "مشهد المطبخ" && m.states.len() == 1);
    ok(&mut e, "state_remove", json!({"name": "مشي"}));
    assert_eq!(ok(&mut e, "motion_arc", json!({"bone": upper})).as_array().unwrap().len(), 48);
}

#[test]
fn gltf_shade_board() {
    let (mut e, l, upper, _) = arm();
    ok(&mut e, "shade_set", json!({"layer": l, "frame": 0, "ids": [1], "soft": 12}));
    assert_eq!(cell(&e, l)[0].shade.unwrap().soft, 12.0);
    ok(&mut e, "board_set", json!({"panels": [{"frame": 0, "seconds": 2, "action": "يدخل"}]}));
    assert_eq!(more::read(&e.doc).board.len(), 1);
    ok(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "rot", "frame": 10, "value": 1.0}));
    let out = risha_core::gltf::export(&e.doc, |_| {}).unwrap();
    let b = &out.bytes;
    assert_eq!(&b[0..4], b"glTF");
    assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize, b.len());
    let n = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
    let j: Value = serde_json::from_slice(&b[20..20 + n]).unwrap();
    assert_eq!(j["skins"][0]["joints"].as_array().unwrap().len(), 3);
    assert!(!j["animations"][0]["channels"].as_array().unwrap().is_empty());
    let tris = risha_core::gltf::triangulate(&[(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (2.0, 1.0), (0.0, 4.0)]);
    let area: f32 = tris.iter().map(|t| { let p = [(0.0f32, 0.0f32), (4.0, 0.0), (4.0, 4.0), (2.0, 1.0), (0.0, 4.0)]; let (a, b, c) = (p[t[0]], p[t[1]], p[t[2]]); ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0 }).sum();
    assert!((area - 10.0).abs() < 1e-4, "{area}");
}

#[test]
fn locked_timeline() {
    let (mut e, _, upper, _) = arm();
    ok(&mut e, "time_lock", json!({"on": true}));
    let key = json!({"op": "set_key", "target": {"type": "bone", "id": upper}, "channel": "rot", "frame": 5, "value": 1.0});
    assert!(e.call("exec", &key).is_err());
    assert!(e.call("arc_keys", &json!({"bone": upper, "from": 0, "to": 5, "bulge": 1})).is_err() || e.doc.tracks.is_empty());
    assert!(e.doc.tracks.is_empty());
    ok(&mut e, "time_lock", json!({"on": false}));
    ok(&mut e, "exec", key);
    assert_eq!(e.doc.tracks.len(), 1);
}

#[test]
fn drawing_picker() {
    let (mut e, l) = engine(vec![line(1, &SQ, 4.0, None)]);
    ok(&mut e, "cell_paste", json!({"layer": l, "from": 0, "frame": 8}));
    let c = &e.doc.layers[0].cells;
    assert_eq!((c.len(), c[1].frame, c[1].strokes.len()), (2, 8, 1));
    assert_ne!(c[0].strokes[0].id, c[1].strokes[0].id);
}
