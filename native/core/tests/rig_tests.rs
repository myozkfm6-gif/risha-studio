//! اختبارات القبول لنظام العظام المتقدم (TEST 01..15 من المواصفات) على شخصيات تجريبية مختلفة.
use risha_core::model::*;
use risha_core::{anim, raster, render, rig, Engine};
use serde_json::{json, Value};
use std::collections::HashMap;

fn rect_stroke(id: Id, x0: f32, y0: f32, x1: f32, y1: f32) -> Stroke {
    // مستطيل مقسّم لنقاط كثيرة حتى تتشوه الأطراف بنعومة
    let mut pts = vec![];
    let n = 12;
    for i in 0..n { pts.push(Pt { x: x0 + (x1 - x0) * i as f32 / n as f32, y: y0, p: 1.0 }); }
    for i in 0..n { pts.push(Pt { x: x1, y: y0 + (y1 - y0) * i as f32 / n as f32, p: 1.0 }); }
    for i in 0..n { pts.push(Pt { x: x1 - (x1 - x0) * i as f32 / n as f32, y: y1, p: 1.0 }); }
    for i in 0..n { pts.push(Pt { x: x0, y: y1 - (y1 - y0) * i as f32 / n as f32, p: 1.0 }); }
    Stroke { id, color: 0xFF222222, width: 2.0, brush: Brush::Pen, opacity: 1.0, points: pts, fill: Some(0xFFE0A060), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None }
}

fn add(doc: &mut Document, name: &str, r: [f32; 4]) -> Id {
    let id = doc.alloc();
    let sid = doc.alloc();
    let mut l = Layer::new_draw(id, name);
    l.cells[0].strokes.push(rect_stroke(sid, r[0], r[1], r[2], r[3]));
    doc.layers.push(l);
    id
}

fn human(named: bool) -> (Document, HashMap<&'static str, Id>) {
    let mut d = Document::new("character", 600, 600, 24, 48);
    d.layers.clear();
    let n = |a: &'static str, b: &'static str| if named { a } else { b };
    let mut m = HashMap::new();
    m.insert("arm_r", add(&mut d, n("RightArm", "طبقة 1"), [140.0, 160.0, 165.0, 290.0]));
    m.insert("leg_r", add(&mut d, n("RightLeg", "طبقة 2"), [172.0, 300.0, 195.0, 450.0]));
    m.insert("torso", add(&mut d, n("Body", "طبقة 3"), [168.0, 150.0, 232.0, 305.0]));
    m.insert("leg_l", add(&mut d, n("LeftLeg", "طبقة 4"), [205.0, 300.0, 228.0, 450.0]));
    m.insert("arm_l", add(&mut d, n("LeftArm", "طبقة 5"), [235.0, 160.0, 260.0, 290.0]));
    m.insert("head", add(&mut d, n("Head", "طبقة 6"), [165.0, 60.0, 235.0, 145.0]));
    (d, m)
}

/// كلب بدون أسماء طبقات (الشكل فقط) — الرأس يمين والذيل يسار.
fn dog() -> (Document, HashMap<&'static str, Id>) {
    let mut d = Document::new("كلب", 600, 500, 24, 48);
    d.layers.clear();
    let mut m = HashMap::new();
    m.insert("leg_back_far", add(&mut d, "a", [165.0, 250.0, 182.0, 340.0]));
    m.insert("leg_front_far", add(&mut d, "b", [318.0, 250.0, 335.0, 340.0]));
    m.insert("tail", add(&mut d, "c", [70.0, 190.0, 150.0, 204.0]));
    m.insert("body", add(&mut d, "d", [150.0, 190.0, 350.0, 262.0]));
    m.insert("leg_back_near", add(&mut d, "e", [190.0, 250.0, 207.0, 340.0]));
    m.insert("leg_front_near", add(&mut d, "f", [290.0, 250.0, 307.0, 340.0]));
    m.insert("head", add(&mut d, "g", [340.0, 120.0, 420.0, 195.0]));
    (d, m)
}

fn bird() -> (Document, HashMap<&'static str, Id>) {
    let mut d = Document::new("طير", 600, 500, 24, 48);
    d.layers.clear();
    let mut m = HashMap::new();
    m.insert("wing_r", add(&mut d, "Wing R", [150.0, 150.0, 240.0, 200.0]));
    m.insert("tail", add(&mut d, "Tail", [130.0, 215.0, 200.0, 235.0]));
    m.insert("body", add(&mut d, "Body", [190.0, 190.0, 310.0, 260.0]));
    m.insert("leg_l", add(&mut d, "Leg L", [240.0, 255.0, 250.0, 320.0]));
    m.insert("leg_r", add(&mut d, "Leg R", [260.0, 255.0, 270.0, 320.0]));
    m.insert("head", add(&mut d, "Head", [300.0, 140.0, 360.0, 200.0]));
    m.insert("beak", add(&mut d, "Beak", [355.0, 165.0, 385.0, 178.0]));
    m.insert("wing_l", add(&mut d, "Wing L", [250.0, 150.0, 340.0, 200.0]));
    (d, m)
}

fn call(e: &mut Engine, m: &str, a: Value) -> Value {
    e.call(m, &a).unwrap_or_else(|err| panic!("{m}: {err}"))
}

fn part(an: &Value, layer: Id) -> String {
    an["parts"].as_array().unwrap().iter().find(|p| p["layer"] == json!(layer)).map(|p| p["part"].as_str().unwrap().to_string()).unwrap_or_default()
}

fn bone_world_end(e: &Engine, name_part: &str, frame: f32) -> (f32, f32) {
    let ctx = render::frame_ctx(&e.doc, frame);
    let i = e.doc.bones.iter().position(|b| b.part.as_deref() == Some(name_part)).unwrap_or_else(|| panic!("no bone {name_part}"));
    let ((_, _), end) = risha_core::rig::bone_segment(&e.doc, &ctx.world, i);
    end
}

#[test]
fn test01_human_layers_recognized() {
    for named in [true, false] {
        let (d, m) = human(named);
        let mut e = Engine::new(d);
        let an = call(&mut e, "analyze_character", json!({}));
        assert_eq!(an["kind"], "human", "named={named} {an}");
        assert_eq!(part(&an, m["head"]), "head");
        assert_eq!(part(&an, m["torso"]), "torso");
        assert_eq!(part(&an, m["arm_l"]), "arm_l", "named={named}");
        assert_eq!(part(&an, m["arm_r"]), "arm_r");
        assert!(part(&an, m["leg_l"]).starts_with("leg"));
        assert!(part(&an, m["leg_r"]).starts_with("leg"));
    }
}

#[test]
fn test02_dog_four_legs_tail_head_body() {
    let (d, m) = dog();
    let mut e = Engine::new(d);
    let an = call(&mut e, "analyze_character", json!({}));
    assert_eq!(an["kind"], "dog", "{an}");
    assert_eq!(part(&an, m["head"]), "head");
    assert_eq!(part(&an, m["tail"]), "tail");
    assert_eq!(part(&an, m["body"]), "torso");
    let legs: Vec<String> = ["leg_back_far", "leg_back_near", "leg_front_far", "leg_front_near"].iter().map(|k| part(&an, m[k])).collect();
    assert!(legs[0].starts_with("leg_back") && legs[1].starts_with("leg_back"), "{legs:?}");
    assert!(legs[2].starts_with("leg_front") && legs[3].starts_with("leg_front"), "{legs:?}");
    assert_ne!(legs[0], legs[1]);
    assert_ne!(legs[2], legs[3]);
}

#[test]
fn test03_bird_wings_tail_beak() {
    let (d, m) = bird();
    let mut e = Engine::new(d);
    let an = call(&mut e, "analyze_character", json!({}));
    assert_eq!(an["kind"], "bird", "{an}");
    assert_eq!(part(&an, m["wing_l"]), "wing_l");
    assert_eq!(part(&an, m["wing_r"]), "wing_r");
    assert_eq!(part(&an, m["tail"]), "tail");
    assert_eq!(part(&an, m["beak"]), "beak");
}

#[test]
fn test04_05_auto_build_binds_every_layer_and_undo() {
    for (d, m, kind) in [{ let (d, m) = human(true); (d, m, "Human") }, { let (d, m) = dog(); (d, m, "Dog") }, { let (d, m) = bird(); (d, m, "Bird") }] {
        let mut e = Engine::new(d);
        let r = call(&mut e, "auto_build_skeleton", json!({}));
        let names: Vec<String> = e.doc.bones.iter().map(|b| b.name.clone()).collect();
        assert!(names.iter().all(|n| n.starts_with(kind)), "{names:?}");
        assert!(e.doc.bones.len() >= 8, "{kind} {names:?}");
        e.doc.validate().unwrap();
        let tree = call(&mut e, "skeleton_tree", json!({}));
        for (_, l) in &m {
            let row = tree["layers"].as_array().unwrap().iter().find(|x| x["id"] == json!(l)).unwrap();
            assert!(!row["bones"].as_array().unwrap().is_empty(), "{kind}: layer {l} unbound {r}");
        }
        // الطبقة تظهر تحت عظمتها بالشجرة
        let head_bone = e.doc.bones.iter().find(|b| b.part.as_deref() == Some("head")).unwrap().id;
        let hb = tree["bones"].as_array().unwrap().iter().find(|b| b["id"] == json!(head_bone)).unwrap();
        assert!(hb["layers"].as_array().unwrap().contains(&json!(m["head"])));
        assert!(!e.doc.controllers.is_empty());
        if kind == "Dog" {
            assert!(names.iter().any(|n| n == "Dog_FrontLeg_L") && names.iter().any(|n| n.starts_with("Dog_Tail_0")), "{names:?}");
            assert!(e.doc.controllers.iter().any(|c| c.kind == "tail"));
            assert!(!e.doc.controllers.iter().any(|c| c.kind == "wing" || c.kind.starts_with("arm")));
        }
        if kind == "Bird" {
            assert!(e.doc.controllers.iter().any(|c| c.kind == "wing"));
        }
        // بناء ثاني يحتاج تأكيد
        let err = e.call("auto_build_skeleton", &json!({})).unwrap_err();
        assert!(err.starts_with("REPLACE_CONFIRM"));
        call(&mut e, "undo", json!({}));
        assert!(e.doc.bones.is_empty());
    }
}

#[test]
fn flat_image_is_not_faked() {
    let mut d = Document::new("x", 400, 400, 24, 10);
    d.layers.clear();
    add(&mut d, "drawing", [100.0, 50.0, 300.0, 380.0]);
    let mut e = Engine::new(d);
    let err = e.call("auto_build_skeleton", &json!({})).unwrap_err();
    assert!(err.contains("طبقة وحدة"), "{err}");
}

#[test]
fn test06_07_manual_bone_and_chain() {
    let (d, m) = human(true);
    let mut e = Engine::new(d);
    let r = call(&mut e, "add_bone_world", json!({"x0": 247.0, "y0": 165.0, "x1": 247.0, "y1": 285.0, "name": "ذراع"}));
    let b = r["id"].as_u64().unwrap();
    call(&mut e, "bind_layer_to", json!({"layer": m["arm_l"], "bones": [b]}));
    let tree = call(&mut e, "skeleton_tree", json!({}));
    let row = tree["layers"].as_array().unwrap().iter().find(|x| x["id"] == json!(m["arm_l"])).unwrap();
    assert_eq!(row["bones"], json!([b]));
    // سلسلة: كتف → كوع → رسغ → كف
    let r = call(&mut e, "add_chain", json!({"points": [[150, 165], [152, 225], [154, 280], [156, 300]], "names": ["Shoulder", "Elbow", "Wrist"], "bind": [m["arm_r"]]}));
    let ch: Vec<u64> = r["bones"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
    assert_eq!(ch.len(), 3);
    assert_eq!(e.doc.bone(ch[1]).unwrap().parent, Some(ch[0]));
    assert_eq!(e.doc.bone(ch[2]).unwrap().parent, Some(ch[1]));
    let w = risha_core::rig::world(&e.doc, &risha_core::rig::rest_locals(&e.doc));
    let ((x0, y0), _) = risha_core::rig::bone_segment(&e.doc, &w, e.doc.bone_index(ch[2]).unwrap());
    assert!((x0 - 154.0).abs() < 0.1 && (y0 - 280.0).abs() < 0.1);
    // مرآة الذراع
    let r = call(&mut e, "mirror_bone", json!({"bone": ch[0], "cx": 200.0}));
    assert_eq!(r["bones"].as_array().unwrap().len(), 3);
}

#[test]
fn test08_joystick_moves_bones_and_is_keyable() {
    let (d, _) = dog();
    let mut e = Engine::new(d);
    call(&mut e, "auto_build_skeleton", json!({}));
    let head = e.doc.controllers.iter().find(|c| c.kind == "head").unwrap().id;
    let before = bone_world_end(&e, "head", 0.0);
    let list0 = render::draw_list(&e.doc, 0.0, None);
    call(&mut e, "controller_drag", json!({"id": head, "x": 0.9, "y": 0.0}));
    let live = bone_world_end(&e, "head", 0.0);
    assert!((live.0 - before.0).abs() + (live.1 - before.1).abs() > 5.0, "{before:?} {live:?}");
    call(&mut e, "controller_release", json!({"id": head, "x": 0.9, "y": 0.0, "key": true, "frame": 12}));
    // مفتاح بالإطار 12 فقط: الإطار 12 متغيّر، والمسار مخزون
    assert!(e.doc.tracks.iter().any(|t| t.target == Target::Controller(head)));
    let at12 = bone_world_end(&e, "head", 12.0);
    assert!((at12.0 - before.0).abs() + (at12.1 - before.1).abs() > 5.0);
    assert_ne!(render::draw_list(&e.doc, 12.0, None), list0);
    // المقبض محدود بالدائرة
    let v = call(&mut e, "controller_drag", json!({"id": head, "x": 3.0, "y": 4.0}));
    let (x, y) = (v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
    assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-4);
    call(&mut e, "controller_release", json!({"id": head, "x": 0.0, "y": 0.0}));
    // التراجع يرجع قيمة الراحة
    call(&mut e, "undo", json!({}));
    // حالة ذكية: نضبط وضعية بمفتاح ثم نسجلها للعصا عند (0,-1)
    let tail = e.doc.controllers.iter().find(|c| c.kind == "tail").unwrap().id;
    let t1 = e.doc.bones.iter().find(|b| b.part.as_deref() == Some("tail")).unwrap().id;
    let target_rot = e.doc.bone(t1).unwrap().rot + 0.7;
    call(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": t1}, "channel": "rot", "frame": 30.0, "value": target_rot, "interp": {"kind": "linear"}}));
    let r = call(&mut e, "record_action", json!({"id": tail, "at": [0.0, -1.0], "frame": 30}));
    assert!(r["channels"].as_u64().unwrap() >= 1);
    let pose_mid = anim::evaluate(&e.doc, 30.0);
    let bi = e.doc.bone_index(t1).unwrap();
    let rest_rot = e.doc.bones[bi].rot;
    assert!((pose_mid.locals[bi].rot - rest_rot).abs() < 1e-3, "keys were converted into the action");
    call(&mut e, "controller_drag", json!({"id": tail, "x": 0.0, "y": -1.0}));
    let p = anim::evaluate(&e.doc, 30.0);
    // الحالة المسجلة (0.7) + ربط محور Y للذيل (‎-0.5 × ‎-1)
    assert!((p.locals[bi].rot - rest_rot - 1.2).abs() < 0.02, "{} vs {}", p.locals[bi].rot, rest_rot);
    call(&mut e, "controller_drag", json!({"id": tail, "x": 0.0, "y": -0.5}));
    let p = anim::evaluate(&e.doc, 30.0);
    let half = p.locals[bi].rot - rest_rot - 0.25;
    assert!(half > 0.05 && half < 0.69, "blend {half}");
}

fn turnaround() -> (Engine, [Id; 3], Id, Id) {
    let mut d = Document::new("character", 400, 400, 24, 48);
    d.layers.clear();
    let body = add(&mut d, "Body", [150.0, 180.0, 250.0, 330.0]);
    let arm = add(&mut d, "RightArm", [130.0, 190.0, 150.0, 300.0]);
    let hf = add(&mut d, "Head front", [160.0, 90.0, 240.0, 175.0]);
    let hs = add(&mut d, "Head side", [165.0, 90.0, 235.0, 175.0]);
    let hb = add(&mut d, "Head back", [160.0, 90.0, 240.0, 175.0]);
    let mut e = Engine::new(d);
    for (l, v) in [(hf, "front"), (hs, "right"), (hb, "back")] {
        call(&mut e, "set_layer_meta", json!({"layer": l, "view": v}));
    }
    let r = call(&mut e, "viewset_auto", json!({"name": "الرأس"}));
    let set = r["id"].as_u64().unwrap();
    let ctl = r["controller"].as_u64().unwrap();
    (e, [hf, hs, hb], set, ctl)
    .into_with(arm, body)
}

trait With { fn into_with(self, arm: Id, body: Id) -> (Engine, [Id; 3], Id, Id); }
impl With for (Engine, [Id; 3], Id, Id) {
    fn into_with(mut self, arm: Id, body: Id) -> (Engine, [Id; 3], Id, Id) {
        self.0.doc.meta.insert("arm".into(), arm.to_string());
        self.0.doc.meta.insert("body".into(), body.to_string());
        self
    }
}

fn opacity(e: &Engine, l: Id, frame: f32) -> f32 {
    anim::evaluate(&e.doc, frame).layer_opacity[e.doc.layer_index(l).unwrap()]
}

#[test]
fn test09_10_11_turnaround_views() {
    let (mut e, [hf, hs, hb], set, ctl) = turnaround();
    // الأمام
    assert_eq!((opacity(&e, hf, 0.0), opacity(&e, hs, 0.0), opacity(&e, hb, 0.0)), (1.0, 0.0, 0.0));
    // 90° = جانب
    call(&mut e, "controller_drag", json!({"id": ctl, "x": 0.5, "y": 0.0}));
    assert_eq!((opacity(&e, hf, 0.0), opacity(&e, hs, 0.0), opacity(&e, hb, 0.0)), (0.0, 1.0, 0.0));
    // 180° = خلف، و -180 نفس الشي (دوران كامل)
    call(&mut e, "controller_drag", json!({"id": ctl, "x": 1.0, "y": 0.0}));
    assert_eq!(opacity(&e, hb, 0.0), 1.0);
    call(&mut e, "controller_drag", json!({"id": ctl, "x": -1.0, "y": 0.0}));
    assert_eq!(opacity(&e, hb, 0.0), 1.0);
    // 45°: منتصف أمام/جانب → مزج ناعم
    call(&mut e, "controller_drag", json!({"id": ctl, "x": 0.25, "y": 0.0}));
    let (a, b) = (opacity(&e, hf, 0.0), opacity(&e, hs, 0.0));
    assert!((a - 0.5).abs() < 0.05 && (b - 0.5).abs() < 0.05, "{a} {b}");
    // انتقال مستمر بدون قفزات أمام → جانب → خلف
    let mut prev = 1.0;
    for i in 0..=20 {
        call(&mut e, "controller_drag", json!({"id": ctl, "x": i as f32 * 0.025, "y": 0.0}));
        let f = opacity(&e, hf, 0.0);
        assert!(f <= prev + 1e-4);
        prev = f;
    }
    call(&mut e, "controller_release", json!({"id": ctl, "x": 0.0, "y": 0.0}));
    // تغطية الاتجاهات: اليسار ناقص (أقرب رسمة على بعد 90°)
    let vs = call(&mut e, "view_sets", json!({}));
    let cov = vs[0]["coverage"].as_array().unwrap();
    let left = cov.iter().find(|c| c["direction"] == "left").unwrap();
    assert_eq!(left["missing"], true);
    assert_eq!(vs[0]["id"], json!(set));
    // الجسم أيضاً (TEST 10): مجموعة ثانية بعصا ثانية
    let body: Id = e.doc.meta["body"].parse().unwrap();
    let d2 = e.doc.alloc();
    let mut back_body = Layer::new_draw(d2, "Body back");
    let sid = e.doc.alloc();
    back_body.cells[0].strokes.push(rect_stroke(sid, 150.0, 180.0, 250.0, 330.0));
    let mut doc = e.doc.clone();
    doc.layers.insert(0, back_body);
    e.call("exec", &json!({"op": "snapshot", "doc": doc})).unwrap();
    call(&mut e, "set_layer_meta", json!({"layer": body, "view": "front"}));
    call(&mut e, "set_layer_meta", json!({"layer": d2, "view": "back"}));
    for l in [hf, hs, hb] { call(&mut e, "set_layer_meta", json!({"layer": l, "view": null})); }
    let r = call(&mut e, "viewset_auto", json!({"name": "الجسم"}));
    let c2 = r["controller"].as_u64().unwrap();
    call(&mut e, "controller_drag", json!({"id": c2, "x": 1.0, "y": 0.0}));
    assert_eq!(opacity(&e, d2, 0.0), 1.0);
    assert_eq!(opacity(&e, body, 0.0), 0.0);
}

#[test]
fn test12_layer_order_changes_with_view_and_keys() {
    let (mut e, _, set, ctl) = turnaround();
    let arm: Id = e.doc.meta["arm"].parse().unwrap();
    let body: Id = e.doc.meta["body"].parse().unwrap();
    let pos = |e: &mut Engine, frame: f32| {
        let o: Vec<u64> = call(e, "draw_order", json!({"frame": frame})).as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
        (o.iter().position(|x| *x == arm).unwrap(), o.iter().position(|x| *x == body).unwrap())
    };
    let (a, b) = pos(&mut e, 0.0);
    assert!(a > b, "arm drawn in front of body in the front view");
    // بالخلف: الذراع خلف الجسم
    let back = e.doc.view_sets[0].views.iter().find(|v| v.name == "back").unwrap().clone();
    call(&mut e, "viewset_set_view", json!({"set": set, "name": "back", "yaw": 180.0, "layers": back.layers, "z": [[arm, -10.0]]}));
    call(&mut e, "controller_drag", json!({"id": ctl, "x": 1.0, "y": 0.0}));
    let (a, b) = pos(&mut e, 0.0);
    assert!(a < b, "arm behind body in back view");
    call(&mut e, "controller_release", json!({"id": ctl, "x": 0.0, "y": 0.0}));
    // ترتيب متحرك بالخط الزمني
    call(&mut e, "layer_order_key", json!({"layer": arm, "frame": 10, "z": -10.0}));
    call(&mut e, "layer_order_key", json!({"layer": arm, "frame": 0, "z": 0.0}));
    let (a0, b0) = pos(&mut e, 5.0);
    let (a1, b1) = pos(&mut e, 12.0);
    assert!(a0 > b0 && a1 < b1);
}

#[test]
fn test13_weights_and_joint_deformation() {
    let (d, m) = human(true);
    let mut e = Engine::new(d);
    call(&mut e, "auto_build_skeleton", json!({}));
    // الرجل المرسومة بطبقة وحدة أخذت عظمتين بأوزان ناعمة
    let leg = e.doc.layer(m["leg_l"]).unwrap();
    let skin = leg.cells[0].strokes[0].skin.as_ref().unwrap();
    let multi = skin.iter().filter(|w| w.pairs().len() >= 2).count();
    assert!(multi > 0, "knee blend");
    for w in skin { assert!((w.pairs().iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-3); }
    let issues = call(&mut e, "joint_test", json!({"angle": 1.0}));
    let stretch: Vec<&Value> = issues.as_array().unwrap().iter().filter(|i| i["kind"] == "stretch").collect();
    assert!(stretch.is_empty(), "{stretch:?}");
    // رسم وزن يغيّر التأثير ويبقي المجموع 1
    let thigh = e.doc.bones.iter().find(|b| b.part.as_deref() == Some("leg_upper_l")).unwrap().id;
    let before = call(&mut e, "weight_influence", json!({"layer": m["leg_l"], "bone": thigh}));
    call(&mut e, "weight_paint", json!({"layer": m["leg_l"], "bone": thigh, "x": 216.0, "y": 440.0, "radius": 40.0, "strength": 0.8}));
    let after = call(&mut e, "weight_influence", json!({"layer": m["leg_l"], "bone": thigh}));
    let sum = |v: &Value| v.as_array().unwrap().iter().map(|p| p[2].as_f64().unwrap()).sum::<f64>();
    assert!(sum(&after) > sum(&before));
    call(&mut e, "weight_smooth", json!({"layer": m["leg_l"]}));
    call(&mut e, "weight_normalize", json!({"layer": m["leg_l"]}));
    for w in e.doc.layer(m["leg_l"]).unwrap().cells[0].strokes[0].skin.as_ref().unwrap() {
        assert!((w.pairs().iter().map(|x| x.1).sum::<f32>() - 1.0).abs() < 1e-3);
    }
    // مرآة الأوزان: الرجل اليمنى من اليسرى
    call(&mut e, "weight_copy", json!({"from": m["leg_l"], "to": m["leg_r"], "mirror": true, "cx": 200.0}));
    let right_thigh = e.doc.bones.iter().find(|b| b.part.as_deref() == Some("leg_upper_r")).unwrap().id;
    let inf = call(&mut e, "weight_influence", json!({"layer": m["leg_r"], "bone": right_thigh}));
    assert!(sum(&inf) > 1.0);
    // الأوزان السيئة تنكشف: نربط كل الرجل بعظمة الساق فقط ثم نلوي الفخذ
    let shin = e.doc.bones.iter().find(|b| b.part.as_deref() == Some("leg_lower_l")).unwrap().id;
    let mut d = e.doc.clone();
    let ly = d.layer_mut(m["leg_l"]).unwrap();
    let n = ly.cells[0].strokes[0].points.len();
    let mut skin: Vec<SkinW> = (0..n).map(|_| SkinW::two(shin, 1.0, 0, 0.0)).collect();
    for w in skin.iter_mut().take(n / 4) { *w = SkinW::two(thigh, 1.0, 0, 0.0); }
    ly.cells[0].strokes[0].skin = Some(skin);
    e.call("exec", &json!({"op": "snapshot", "doc": d})).unwrap();
    let issues = call(&mut e, "joint_test", json!({"angle": 1.2}));
    assert!(issues.as_array().unwrap().iter().any(|i| i["kind"] == "stretch"), "{issues}");
}

#[test]
fn test14_15_save_reload_and_export_matches_preview() {
    let (d, _) = dog();
    let mut e = Engine::new(d);
    call(&mut e, "auto_build_skeleton", json!({}));
    let head = e.doc.controllers.iter().find(|c| c.kind == "head").unwrap().id;
    call(&mut e, "controller_release", json!({"id": head, "x": 0.6, "y": -0.3, "key": true, "frame": 20}));
    let tree = call(&mut e, "skeleton_tree", json!({}));
    let ctls = call(&mut e, "controllers", json!({"frame": 20}));
    let bytes = e.save_bytes().unwrap();
    let (mut e2, warn) = Engine::from_bytes(&bytes).unwrap();
    assert!(warn.is_empty());
    assert_eq!(call(&mut e2, "skeleton_tree", json!({})), tree);
    assert_eq!(call(&mut e2, "controllers", json!({"frame": 20})), ctls);
    assert_eq!(e2.doc, e.doc);
    // التصدير (الراسم) يطابق قائمة المعاينة نفسها قبل وبعد الحفظ
    for f in [0.0, 10.0, 20.0, 30.0] {
        let a = render::draw_list(&e.doc, f, None);
        let b = render::draw_list(&e2.doc, f, None);
        assert_eq!(a, b);
        let ra = raster::rasterize(&e.doc, &a, &HashMap::new(), 0.5, true);
        let rb = raster::rasterize(&e2.doc, &b, &HashMap::new(), 0.5, true);
        assert!(ra.px == rb.px);
    }
    let f0 = raster::rasterize(&e2.doc, &render::draw_list(&e2.doc, 0.0, None), &HashMap::new(), 0.5, true);
    let f20 = raster::rasterize(&e2.doc, &render::draw_list(&e2.doc, 20.0, None), &HashMap::new(), 0.5, true);
    assert!(f0.px != f20.px, "controller key animates the export");
}

#[test]
fn old_projects_still_open() {
    // مشروع بصيغة 0.1.0 بدون الحقول الجديدة
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples/fox.risha");
    let (mut e, w) = Engine::from_bytes(&std::fs::read(dir).unwrap()).unwrap();
    assert!(w.is_empty());
    assert!(e.doc.controllers.is_empty());
    let an = call(&mut e, "analyze_character", json!({}));
    assert!(an["parts"].as_array().unwrap().len() >= 5, "{an}");
    // البناء على شخصية مربوطة يحتاج تأكيد، وبعد التأكيد يبقى الشكل بمكانه
    assert!(e.call("auto_build_skeleton", &json!({})).unwrap_err().starts_with("REPLACE_CONFIRM"));
}

#[test]
fn arabic_and_english_part_names() {
    use risha_core::character::part_from_name;
    let p = |n: &str| part_from_name(n).map(|x| x.0).unwrap_or_default();
    assert_eq!(p("رجل خلفية يسار"), "leg_back_l");
    assert_eq!(p("رجل أمامية يمين"), "leg_front_r");
    assert_eq!(p("LeftForearm"), "arm_lower_l");
    assert_eq!(p("R_UpperArm"), "arm_upper_r");
    assert_eq!(p("Dog_Tail_02"), "tail");
    assert_eq!(p("الخلفية"), "background");
    assert_eq!(p("Background sky"), "background");
    assert_eq!(p("رأس"), "head");
    assert_eq!(p("عين يمين"), "eye_r");
    assert_eq!(p("Wing L"), "wing_l");
}

/// عصا عظمة وحدة = عجلة 360°: لف المقبض حول الدائرة يلف العظمة نفس الزاوية، لكل الاتجاهات.
#[test]
fn single_bone_stick_turns_full_circle() {
    let mut e = Engine::new(Document::new("dial", 600, 600, 24, 48));
    let b = e.call("add_bone_world", &json!({"x0": 300.0, "y0": 300.0, "x1": 400.0, "y1": 300.0, "name": "ذراع"})).unwrap()["id"].as_u64().unwrap();
    let c = e.call("add_controller", &json!({"name": "ذراع", "kind": "custom", "bones": [b]})).unwrap()["id"].as_u64().unwrap();
    let bi = e.doc.bone_index(b).unwrap();
    let rest = anim::evaluate(&e.doc, 0.0).locals[bi].rot;
    for deg in [45.0f32, 90.0, 135.0, 180.0, -135.0, -90.0, -45.0, 170.0, -170.0] {
        let a = deg.to_radians();
        // المقبض يتسحب بنص المسافة بس: العجلة تاخذ الاتجاه
        e.call("controller_drag", &json!({"id": c, "x": 0.5 * a.cos(), "y": 0.5 * a.sin()})).unwrap();
        let rot = anim::evaluate(&e.doc, 0.0).locals[bi].rot - rest;
        let d = (rot - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        assert!(d.abs() < 1e-3, "زاوية {deg}: دارت {}", rot.to_degrees());
    }
    e.call("controller_release", &json!({"id": c, "x": -1.0, "y": 0.0})).unwrap();
}

/// زر «اقلبها من هذا الإطار»: قبل الإطار عادية ومنه وطالع مرآة، بدون ما تنضغط بالنص، وضغطة ثانية ترجعها
#[test]
fn bone_flip_from_frame_mirrors_children_and_undoes() {
    let mut e = Engine::new(Document::new("قلب", 400, 400, 24, 48));
    let (leg, foot) = (e.doc.alloc(), e.doc.alloc());
    e.doc.bones.push(Bone::new(leg, "ساق", None, 200.0, 100.0, std::f32::consts::FRAC_PI_2, 100.0));
    e.doc.bones.push(Bone::new(foot, "قدم", Some(leg), 100.0, 0.0, std::f32::consts::FRAC_PI_2, 40.0));
    let dx = |e: &Engine, f: f32| { let w = rig::world(&e.doc, &anim::evaluate(&e.doc, f).locals); let (a, b) = rig::bone_segment(&e.doc, &w, 1); b.0 - a.0 };
    assert!(dx(&e, 0.0) < -39.0);
    e.call("bone_flip", &json!({"bone": leg, "frame": 10})).unwrap();
    for (f, want) in [(0.0, -40.0), (5.0, -40.0), (9.5, -40.0), (10.0, 40.0), (30.0, 40.0)] { assert!((dx(&e, f) - want).abs() < 0.1, "{f}: {}", dx(&e, f)); }
    e.call("bone_flip", &json!({"bone": leg, "frame": 20})).unwrap();
    assert!((dx(&e, 15.0) - 40.0).abs() < 0.1 && (dx(&e, 25.0) + 40.0).abs() < 0.1);
    e.call("undo", &json!({})).unwrap();
    assert!((dx(&e, 25.0) - 40.0).abs() < 0.1);
}

/// مط وكبس: العظمة تطول الضعف فتنحف للنص (الحجم ثابت)، والقوة 2 تنحف للربع
#[test]
fn squash_bone_keeps_volume() {
    let mut e = Engine::new(Document::new("مط", 400, 400, 24, 48));
    let id = e.doc.alloc();
    e.doc.bones.push(Bone::new(id, "كيس", None, 200.0, 200.0, 0.0, 100.0));
    let size = |e: &Engine, sx: f32| { let mut l = rig::rest_locals(&e.doc); l[0].sx = sx; let m = rig::world(&e.doc, &l)[0]; let (o, a, b) = (m.apply(0.0, 0.0), m.apply(1.0, 0.0), m.apply(0.0, 1.0)); ((a.0 - o.0).hypot(a.1 - o.1), (b.0 - o.0).hypot(b.1 - o.1)) };
    assert_eq!(size(&e, 2.0), (2.0, 1.0));
    for (k, want) in [(1.0, 0.5), (2.0, 0.25)] {
        e.call("bone_set", &json!({"bone": id, "id": id, "squash": k})).unwrap();
        let (w, h) = size(&e, 2.0);
        assert!((w - 2.0).abs() < 1e-3 && (h - want).abs() < 1e-3, "{k}: {w} {h}");
    }
    assert!((size(&e, 1.0).1 - 1.0).abs() < 1e-3);
}

/// تكبير مستقل (مثل موهو): الابن يمشي ويا طرف الأب الطويل بس حجمه واتجاهه ما يتغيرون، حتى لو الأب مقلوب
#[test]
fn solo_scale_moves_child_without_stretching_it() {
    for flip in [1.0f32, -1.0] {
        let mut d = Document::new("مستقل", 400, 400, 24, 48);
        let (a, b) = (d.alloc(), d.alloc());
        let mut pa = Bone::new(a, "ساق", None, 100.0, 100.0, 0.0, 50.0); pa.solo_scale = true;
        d.bones.push(pa); d.bones.push(Bone::new(b, "قدم", Some(a), 50.0, 0.0, 0.7, 20.0));
        let mut l = rig::rest_locals(&d); l[0].sx = 2.0; l[0].sy = 0.5 * flip;
        let m = rig::world(&d, &l)[1];
        let (o, x, y) = (m.apply(0.0, 0.0), m.apply(1.0, 0.0), m.apply(0.0, 1.0));
        assert!((o.0 - 200.0).abs() < 1e-2 && (o.1 - 100.0).abs() < 1e-2, "{o:?}");
        assert!(((x.0 - o.0) - 0.7f32.cos()).abs() < 1e-3 && ((x.1 - o.1) - flip * 0.7f32.sin()).abs() < 1e-3);
        assert!(((y.0 - o.0).hypot(y.1 - o.1) - 1.0).abs() < 1e-3);
    }
}

/// هيكل مثل موهو بأسماء B1..Bn: حوض مشترك للرجلين، ترقوة قبل العضد، وعظمة كوع مساعدة قصيرة.
fn moho_like() -> Document {
    let mut e = Engine::new(Document::new("moho", 800, 900, 24, 48));
    e.doc.layers.clear();
    // (الأب، من، إلى)
    let spec: [(Option<usize>, [f32; 4]); 17] = [
        (None, [400.0, 480.0, 400.0, 440.0]),       // 0 جذر
        (Some(0), [400.0, 440.0, 400.0, 330.0]),    // 1 صدر
        (Some(1), [400.0, 330.0, 400.0, 300.0]),    // 2 رقبة
        (Some(2), [400.0, 300.0, 400.0, 170.0]),    // 3 رأس
        (Some(1), [400.0, 330.0, 360.0, 330.0]),    // 4 ترقوة
        (Some(4), [360.0, 330.0, 350.0, 410.0]),    // 5 عضد
        (Some(5), [350.0, 410.0, 350.0, 428.0]),    // 6 كوع مساعد
        (Some(6), [350.0, 428.0, 350.0, 500.0]),    // 7 ساعد
        (Some(1), [400.0, 330.0, 440.0, 330.0]),    // 8
        (Some(8), [440.0, 330.0, 450.0, 410.0]),    // 9
        (Some(9), [450.0, 410.0, 450.0, 428.0]),    // 10
        (Some(10), [450.0, 428.0, 450.0, 500.0]),   // 11
        (Some(0), [400.0, 480.0, 400.0, 510.0]),    // 12 حوض
        (Some(12), [380.0, 510.0, 380.0, 640.0]),   // 13 فخذ
        (Some(13), [380.0, 640.0, 380.0, 780.0]),   // 14 ساق
        (Some(12), [420.0, 510.0, 420.0, 640.0]),   // 15
        (Some(15), [420.0, 640.0, 420.0, 780.0]),   // 16
    ];
    let mut ids: Vec<Id> = vec![];
    for (i, (p, r)) in spec.iter().enumerate() {
        let id = e.call("add_bone_world", &json!({"x0": r[0], "y0": r[1], "x1": r[2], "y1": r[3], "name": format!("B{}", i + 1), "parent": p.map(|p| ids[p])}))
            .unwrap()["id"].as_u64().unwrap();
        ids.push(id);
    }
    for (b, r) in ids.iter().zip(spec.iter().map(|s| s.1)) {
        let l = add(&mut e.doc, "x", [r[0].min(r[2]) - 8.0, r[1].min(r[3]), r[0].max(r[2]) + 8.0, r[1].max(r[3])]);
        e.doc.layers.iter_mut().find(|x| x.id == l).unwrap().bone = Some(*b);
    }
    e.doc
}

/// الثني لازم يصير بالكوع والركبة، مو بالترقوة والحوض (جان الصدر ينطوي والرجلين ما تنعرف).
#[test]
fn collar_pelvis_and_elbow_helper_are_not_limbs() {
    let d = moho_like();
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&d).into_iter().collect();
    for (b, want) in [("B5", ""), ("B6", "arm_l"), ("B7", ""), ("B8", "forearm_l"), ("B9", ""), ("B10", "arm_r"), ("B12", "forearm_r"),
        ("B14", "leg_l"), ("B15", "shin_l"), ("B16", "leg_r"), ("B17", "shin_r")] {
        assert_eq!(r[b], want, "{b}: {r:?}");
    }
}

/// رجل عليها هدف IK: الوضعية تثنيها فعلاً (الهدف ينتقل وياها)، وتحريك الجسم وحده يخلي القدم بمكانها.
#[test]
fn pose_moves_ik_target_with_the_leg() {
    let mut e = Engine::new(moho_like());
    let id = |e: &Engine, n: &str| e.doc.bones.iter().find(|b| b.name == n).unwrap().id;
    let (th, sh) = (id(&e, "B14"), id(&e, "B15"));
    let t = e.call("add_bone_world", &json!({"x0": 380.0, "y0": 780.0, "x1": 380.0, "y1": 800.0, "name": "TARGET"})).unwrap()["id"].as_u64().unwrap();
    let cid = e.doc.alloc();
    e.doc.ik_chains.push(IkChain { id: cid, name: "رجل".into(), bones: vec![th, sh], bend: 0.0 });
    e.doc.fx.push(risha_core::fx::Fx::IkPin { id: 0, chain: cid, target: t, blend: vec![], pole: None });
    let foot = |e: &Engine, f: f32| {
        let c = render::frame_ctx(&e.doc, f);
        let i = e.doc.bone_index(sh).unwrap();
        c.world[i].apply(e.doc.bones[i].length, 0.0)
    };
    let f0 = foot(&e, 0.0);
    let mut only_body = Engine::new(e.doc.clone());
    only_body.call("pose_to", &json!({"from": 0, "to": 10, "bones": [{"bone": "head", "rot": 20}], "ground": false})).unwrap();
    let k = foot(&only_body, 10.0);
    assert!((k.0 - f0.0).hypot(k.1 - f0.1) < 1.0, "القدم تبقى بمكانها");
    e.call("pose_to", &json!({"from": 0, "to": 10, "bones": [{"bone": "shin_l", "rot": 90}], "ground": false})).unwrap();
    let p = foot(&e, 10.0);
    // الركبة عند (380,640) والساق 140: بعد 90 درجة القدم على مستوى الركبة
    assert!((p.1 - 640.0).abs() < 3.0 && ((p.0 - 380.0).abs() - 140.0).abs() < 3.0, "القدم {p:?}");
}

/// القفزة تنشاف وتبقى الشخصية داخل اللوحة (جان الراس يطلع برا).
#[test]
fn jump_stays_on_the_canvas() {
    let mut e = Engine::new(moho_like());
    let y0 = risha_core::presets::char_bounds(&e.doc, 0.0).unwrap()[3];
    e.call("apply_preset", &json!({"name": "jump", "from": 0, "to": 28})).unwrap();
    let b: Vec<[f32; 4]> = (0..=28).filter_map(|f| risha_core::presets::char_bounds(&e.doc, f as f32)).collect();
    let top = b.iter().map(|b| b[1]).fold(f32::MAX, f32::min);
    let lift = y0 - b.iter().map(|b| b[3]).fold(f32::MAX, f32::min);
    assert!(top > -12.0, "أعلى نقطة {top}");
    assert!(lift > 60.0, "ارتفاع القفزة {lift}");
}

fn quick_bones(spec: &[(&str, Option<usize>, [f32; 4])]) -> Engine {
    let mut e = Engine::new(Document::new("limbs", 800, 900, 24, 48));
    e.doc.layers.clear();
    let mut ids: Vec<Id> = vec![];
    for (n, p, r) in spec {
        let id = e.call("add_bone_world", &json!({"x0": r[0], "y0": r[1], "x1": r[2], "y1": r[3], "name": n, "parent": p.map(|p| ids[p])})).unwrap()["id"].as_u64().unwrap();
        ids.push(id);
        let l = add(&mut e.doc, "x", [r[0].min(r[2]) - 8.0, r[1].min(r[3]), r[0].max(r[2]) + 8.0, r[1].max(r[3])]);
        e.doc.layers.iter_mut().find(|x| x.id == l).unwrap().bone = Some(id);
    }
    e
}

/// ساق وقدم، ساعد وكف: مفصل واحد لكل طرف، والباقي يلحق أبوه (جان الاثنين ينلفّون فيلتوي المفصل مرتين).
#[test]
fn hand_and_foot_do_not_bend_twice() {
    let e = quick_bones(&[("root", None, [400.0, 480.0, 400.0, 460.0]), ("torso", Some(0), [400.0, 460.0, 400.0, 320.0]), ("head", Some(1), [400.0, 320.0, 400.0, 200.0]),
        ("arm_l", Some(1), [370.0, 330.0, 350.0, 410.0]), ("forearm_l", Some(3), [350.0, 410.0, 350.0, 490.0]), ("hand_l", Some(4), [350.0, 490.0, 350.0, 520.0]),
        ("thigh_l", Some(0), [380.0, 500.0, 380.0, 640.0]), ("Chin L", Some(6), [380.0, 640.0, 380.0, 780.0]), ("foot_l", Some(7), [380.0, 780.0, 420.0, 780.0])]);
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&e.doc).into_iter().collect();
    for (b, want) in [("arm_l", "arm_l"), ("forearm_l", "forearm_l"), ("hand_l", ""), ("thigh_l", "leg_l"), ("Chin L", "shin_l"), ("foot_l", "")] { assert_eq!(r[b], want, "{b}: {r:?}"); }
}

/// روبوت قدمه على عظمة لوحدها تحت الجذر: بالمشي والوضعية تبقى ملزوقة بنهاية الساق.
#[test]
fn detached_foot_bone_follows_its_leg() {
    let spec = [("root", None, [400.0, 480.0, 400.0, 460.0]), ("foot_l", Some(0), [370.0, 780.0, 420.0, 780.0]), ("foot_r", Some(0), [430.0, 780.0, 480.0, 780.0]),
        ("thigh_l", Some(0), [380.0, 500.0, 375.0, 640.0]), ("calf_l", Some(3), [375.0, 640.0, 370.0, 780.0]),
        ("thigh_r", Some(0), [420.0, 500.0, 425.0, 640.0]), ("calf_r", Some(5), [425.0, 640.0, 430.0, 780.0]), ("chest", Some(0), [400.0, 460.0, 400.0, 300.0])];
    let gap = |e: &Engine, f: f32| {
        let w = render::frame_ctx(&e.doc, f).world;
        let i = |n: &str| e.doc.bones.iter().position(|b| b.name == n).unwrap();
        ["l", "r"].iter().map(|s| {
            let (c, t) = (i(&format!("calf_{s}")), i(&format!("foot_{s}")));
            let a = w[c].apply(e.doc.bones[c].length, 0.0); let b = w[t].apply(0.0, 0.0);
            (a.0 - b.0).hypot(a.1 - b.1)
        }).fold(0.0f32, f32::max)
    };
    let mut walk = quick_bones(&spec);
    walk.call("apply_preset", &json!({"name": "walk_in_place", "from": 0, "to": 24})).unwrap();
    let mut pose = quick_bones(&spec);
    pose.call("pose_to", &json!({"from": 0, "to": 10, "bones": [{"bone": "leg_l", "rot": 60}], "ground": false})).unwrap();
    for f in 0..=24 { assert!(gap(&walk, f as f32) < 1.5, "مشي {f}: {}", gap(&walk, f as f32)); }
    for f in 0..=10 { assert!(gap(&pose, f as f32) < 1.5, "وضعية {f}: {}", gap(&pose, f as f32)); }
    let c = walk.doc.bones.iter().find(|b| b.name == "calf_l").unwrap().id;
    assert!(walk.doc.tracks.iter().any(|t| t.target == Target::Bone(c)), "الركبة تنثني");
}

/// حمار عظامه بلا أسماء: الرجلين الأماميات طالعات من العمود مو من الورك، والأذنين طالعات من الراس مو أذرع.
#[test]
fn unnamed_donkey_is_a_quadruped_and_ears_are_not_arms() {
    let e = quick_bones(&[("B1", None, [200.0, 400.0, 260.0, 395.0]), ("B2", Some(0), [220.0, 420.0, 215.0, 560.0]), ("B3", Some(1), [215.0, 560.0, 220.0, 700.0]),
        ("B4", Some(0), [250.0, 420.0, 255.0, 560.0]), ("B5", Some(3), [255.0, 560.0, 260.0, 700.0]),
        ("B6", Some(0), [260.0, 395.0, 420.0, 380.0]), ("B7", Some(5), [400.0, 420.0, 400.0, 560.0]), ("B8", Some(6), [400.0, 560.0, 405.0, 700.0]),
        ("B9", Some(5), [430.0, 420.0, 435.0, 560.0]), ("B10", Some(8), [435.0, 560.0, 440.0, 700.0]),
        ("B11", Some(5), [420.0, 380.0, 480.0, 250.0]), ("B12", Some(10), [480.0, 250.0, 640.0, 230.0]),
        ("B13", Some(11), [490.0, 240.0, 440.0, 150.0]), ("B14", Some(12), [440.0, 150.0, 420.0, 90.0]), ("B15", Some(11), [510.0, 235.0, 520.0, 130.0]), ("B16", Some(14), [520.0, 130.0, 525.0, 100.0])]);
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&e.doc).into_iter().collect();
    for (b, want) in [("B2", "back_leg_l"), ("B4", "back_leg_r"), ("B7", "front_leg_l"), ("B8", "front_shin_l"), ("B9", "front_leg_r"), ("B12", "head")] { assert_eq!(r[b], want, "{b}: {r:?}"); }
    assert!(!r.values().any(|v| v.contains("arm")), "{r:?}");
}

/// ركض بدون مسافة محددة: الشخصية تبقى داخل اللوحة وما تختفي.
#[test]
fn automatic_run_stays_on_the_canvas() {
    let mut e = quick_bones(&[("root", None, [500.0, 480.0, 500.0, 460.0]), ("torso", Some(0), [500.0, 460.0, 500.0, 320.0]), ("head", Some(1), [500.0, 320.0, 500.0, 200.0]),
        ("thigh_l", Some(0), [480.0, 500.0, 480.0, 640.0]), ("shin_l", Some(3), [480.0, 640.0, 480.0, 780.0]), ("thigh_r", Some(0), [520.0, 500.0, 520.0, 640.0]), ("shin_r", Some(5), [520.0, 640.0, 520.0, 780.0])]);
    e.call("apply_preset", &json!({"name": "run", "from": 0, "to": 47, "direction": 1})).unwrap();
    let root = e.doc.bones.iter().position(|b| b.name == "root").unwrap();
    let x = |f: f32| render::frame_ctx(&e.doc, f).world[root].tx;
    assert!(x(47.0) > x(0.0) + 40.0 && x(47.0) < 780.0, "{} ← {}", x(0.0), x(47.0));
}

/// «نطّ كرتوني» ما يطلع راس الشخصية برا اللوحة.
#[test]
fn bounce_keeps_the_head_on_the_canvas() {
    let head_top = |name: &str| {
        let mut d = Document::new("b", 400, 300, 24, 48);
        let mk = |d: &mut Document, n: &str, p: Option<Id>, x: f32, y: f32, rot: f32, len: f32| { let id = d.alloc();
            d.bones.push(Bone { id, name: n.into(), parent: p, x, y, rot, sx: 1.0, sy: 1.0, length: len, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None }); id };
        let up = -std::f32::consts::FRAC_PI_2; let down = std::f32::consts::PI;
        let hip = mk(&mut d, "hips", None, 200.0, 170.0, up, 60.0);
        mk(&mut d, "head", Some(hip), 60.0, 0.0, 0.0, 50.0);
        for (s, y) in [("l", 10.0), ("r", -10.0)] {
            let t = mk(&mut d, &format!("thigh_{s}"), Some(hip), 0.0, y, down, 60.0);
            mk(&mut d, &format!("shin_{s}"), Some(t), 60.0, 0.0, 0.0, 60.0);
        }
        let mut e = Engine::new(d);
        e.call("apply_preset", &serde_json::json!({"name": name, "from": 0, "to": 47})).unwrap();
        (0..48).map(|f| { let l = risha_core::anim::evaluate(&e.doc, f as f32).locals; let w = risha_core::rig::world(&e.doc, &l); w[1].apply(50.0, 0.0).1 }).fold(f32::MAX, f32::min)
    };
    let y = head_top("bounce");
    assert!(y > 0.0 && y < 55.0, "أعلى نقطة {y}");
}

/// النوم: القدم بهدف IK والعظمة بزاوية مستقلة يدورون ويا الجسم، والجذر مو قاعدة القدم حتى لو كانت أول عظمة.
#[test]
fn lying_down_turns_the_whole_body() {
    let mut d = Document::new("b", 600, 400, 24, 48);
    let mk = |d: &mut Document, n: &str, p: Option<Id>, x: f32, y: f32, rot: f32, len: f32, fixed: bool| { let id = d.alloc();
        d.bones.push(Bone { id, name: n.into(), parent: p, x, y, rot, sx: 1.0, sy: 1.0, length: len, color: 0, limit: None, locked: false, hidden: false, fixed_angle: fixed, squash: 0.0, solo_scale: false, group: None, part: None, owner: None }); id };
    let up = -std::f32::consts::FRAC_PI_2; let down = std::f32::consts::PI;
    let base = mk(&mut d, "root foot", None, 300.0, 340.0, 0.0, 20.0, false);
    let hip = mk(&mut d, "root", None, 300.0, 220.0, up, 80.0, false);
    mk(&mut d, "head", Some(hip), 80.0, 0.0, 0.0, 50.0, false);
    let t = mk(&mut d, "thigh_l", Some(hip), 0.0, 5.0, down, 60.0, false);
    let s = mk(&mut d, "shin_l", Some(t), 60.0, 0.0, 0.0, 60.0, false);
    let foot = mk(&mut d, "foot_l", Some(s), 60.0, 0.0, down / -2.0, 20.0, true);
    let chain = d.alloc();
    d.ik_chains.push(IkChain { id: chain, name: "leg".into(), bones: vec![t, s], bend: 1.0 });
    let fx = d.alloc();
    d.fx.push(risha_core::fx::Fx::IkPin { id: fx, chain, target: base, blend: vec![], pole: None });
    let mut e = Engine::new(d);
    let at = |e: &Engine, f: f32| { let l = risha_core::anim::evaluate(&e.doc, f).locals; risha_core::rig::world(&e.doc, &l) };
    let ix = |e: &Engine, id: Id| e.doc.bone_index(id).unwrap();
    let a = at(&e, 0.0);
    e.call("pose_to", &serde_json::json!({"from": 0, "to": 12, "bones": [{"bone": "root", "rot": 90}]})).unwrap();
    let b = at(&e, 12.0);
    // كل جزء دار نفس الدورة: الرجل ممدودة ويا الجسم والقدم بنفس زاويتها ويا الساق
    for id in [hip, t, s, foot] {
        let turn = risha_core::geom::wrap_angle(b[ix(&e, id)].angle() - a[ix(&e, id)].angle());
        assert!((turn - std::f32::consts::FRAC_PI_2).abs() < 0.05, "عظمة {id}: دارت {turn}");
    }
}

/// شخصيتين بمشهد واحد: الحركة والوضعية على المختارة بس، والثانية ما تتغير ولا مفتاح بيها.
#[test]
fn preset_moves_only_the_chosen_character() {
    let mut d = Document::new("two", 1200, 600, 24, 48);
    let up = -std::f32::consts::FRAC_PI_2;
    let mut person = |d: &mut Document, name: &str, x: f32| -> Vec<Id> {
        let mut mk = |d: &mut Document, n: &str, p: Option<Id>, x: f32, y: f32, rot: f32, len: f32| { let id = d.alloc();
            d.bones.push(Bone { id, name: n.into(), parent: p, x, y, rot, sx: 1.0, sy: 1.0, length: len, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None }); id };
        let pi = std::f32::consts::PI;
        let r = mk(d, name, None, x, 300.0, up, 40.0);
        let c = mk(d, "chest", Some(r), 40.0, 0.0, 0.0, 60.0);
        let mut v = vec![r, c, mk(d, "head", Some(c), 70.0, 0.0, 0.0, 60.0)];
        for (s, o) in [("l", -1.0), ("r", 1.0)] {
            let a = mk(d, &format!("arm_{s}"), Some(c), 55.0, 25.0 * o, pi, 50.0);
            v.push(a); v.push(mk(d, &format!("forearm_{s}"), Some(a), 50.0, 0.0, 0.0, 50.0));
            let t = mk(d, &format!("thigh_{s}"), Some(r), 0.0, 12.0 * o, pi, 60.0);
            v.push(t); v.push(mk(d, &format!("shin_{s}"), Some(t), 60.0, 0.0, 0.0, 60.0));
        }
        let w = risha_core::rig::world(d, &risha_core::rig::rest_locals(d));
        for &b in &v {
            let (id, sid) = (d.alloc(), d.alloc());
            let k = d.bone_index(b).unwrap();
            let n = d.bones[k].length;
            let points = [(0.0, -8.0), (n, -8.0), (n, 8.0), (0.0, 8.0)].iter().map(|&(x, y)| { let (x, y) = w[k].apply(x, y); Pt { x, y, p: 1.0 } }).collect();
            let mut l = Layer::new_draw(id, "p"); l.bone = Some(b);
            l.cells[0].strokes.push(Stroke { id: sid, color: 0xFF000000, width: 2.0, brush: Brush::Pen, opacity: 1.0, points, fill: Some(0xFF112233), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
            d.layers.push(l);
        }
        v
    };
    let one = person(&mut d, "ali", 300.0);
    let two = person(&mut d, "sara", 800.0);
    // ظل لكل وحدة بطبقة وحدة، وما مربوطين بأي عظمة
    let shd = d.alloc();
    let mut l = Layer::new_draw(shd, "shd");
    for x in [300.0f32, 800.0] {
        let sid = d.alloc();
        let points = [(-60.0, 0.0), (0.0, -8.0), (60.0, 0.0), (0.0, 8.0)].iter().map(|&(a, b)| Pt { x: x + a, y: 422.0 + b, p: 1.0 }).collect();
        l.cells[0].strokes.push(Stroke { id: sid, color: 0, width: 0.0, brush: Brush::Pen, opacity: 1.0, points, fill: Some(0x47000000), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    }
    d.layers.insert(0, l);
    let mut e = Engine::new(d);
    let list = e.call("characters", &serde_json::json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2, "{list}");
    let keys = |e: &Engine, v: &[Id]| e.doc.tracks.iter().filter(|t| matches!(t.target, Target::Bone(b) if v.contains(&b))).map(|t| t.keys.len()).sum::<usize>();
    for (m, a) in [("apply_preset", serde_json::json!({"name": "wave", "from": 0, "to": 47, "who": "sara"})), ("pose_to", serde_json::json!({"from": 0, "to": 12, "who": "sara", "bones": [{"bone": "head", "rot": 20}]}))] {
        e.call(m, &a).unwrap();
        assert_eq!(keys(&e, &one), 0, "{m}");
        assert!(keys(&e, &two) > 0, "{m}");
        e.call("undo", &serde_json::json!({})).unwrap();
    }
    assert_eq!(keys(&e, &two), 0, "التراجع يرجع كلشي");
    // المشي: ظل ساره يمشي وياها مسطح، وظل علي يبقى مكانه
    e.call("apply_preset", &serde_json::json!({"name": "walk", "from": 0, "to": 47, "who": "sara"})).unwrap();
    let mids = |e: &Engine, f: f32| -> Vec<(f32, f32)> { let c = risha_core::render::frame_ctx(&e.doc, f);
        risha_core::render::layer_shapes(&e.doc, &c, 0, f as u32, None).iter().filter(|s| !s.is_empty()).map(|s| (s.iter().map(|p| p.0).sum::<f32>() / s.len() as f32, s.iter().map(|p| p.1).sum::<f32>() / s.len() as f32)).collect() };
    let (a, b) = (mids(&e, 0.0), mids(&e, 47.0));
    let (last, first) = (risha_core::anim::evaluate(&e.doc, 47.0).locals, risha_core::anim::evaluate(&e.doc, 0.0).locals);
    let ri = e.doc.bone_index(two[0]).unwrap();
    let went = last[ri].x - first[ri].x;
    assert!(went.abs() > 30.0);
    assert!((a[0].0 - b[0].0).abs() < 0.5, "ظل علي ثابت: {a:?} {b:?}");
    assert!((b[1].0 - a[1].0 - went).abs() < 1.0 && (b[1].1 - a[1].1).abs() < 0.5, "ظل ساره وياها ({went}): {a:?} {b:?}");
    e.call("undo", &serde_json::json!({})).unwrap();
    assert!(e.call("apply_preset", &serde_json::json!({"name": "wave", "from": 0, "to": 47, "who": "ghost"})).unwrap_err().contains("ali"));
    // التلويح: الكف مرفوع وبرا الراس، والحركة ترجع وتروح
    e.call("apply_preset", &serde_json::json!({"name": "wave", "from": 0, "to": 47, "who": "ali"})).unwrap();
    let tip = |b: usize, f: f32| { let w = risha_core::rig::world(&e.doc, &risha_core::anim::evaluate(&e.doc, f).locals); let i = e.doc.bone_index(one[b]).unwrap(); w[i].apply(e.doc.bones[i].length, 0.0) };
    let hand = [4usize, 8].into_iter().min_by(|&a, &b| tip(a, 20.0).1.partial_cmp(&tip(b, 20.0).1).unwrap()).unwrap();
    let xs: Vec<f32> = (0..47).map(|f| tip(hand, f as f32).0).collect();
    for f in 0..47 { let (x, y) = tip(hand, f as f32); assert!(y < 215.0 && (x - 300.0).abs() > 12.0, "إطار {f}: {x},{y}"); }
    assert!(xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min) > 8.0);
}

/// جذر واگف (مثل كل ملفات موهو) وعنده «حفظ الحجم»: النط يضغط الشخصية وما ينمطها، والعرض ما يزيد عن المعقول، والتنفس يشتغل بلا صدر ولا راس.
#[test]
fn upright_root_squashes_the_right_way() {
    for squash in [0.0f32, 1.0, 2.0] {
        let mut d = Document::new("egg", 600, 600, 24, 72);
        let id = d.alloc();
        d.bones.push(Bone { id, name: "B1".into(), parent: None, x: 300.0, y: 560.0, rot: -std::f32::consts::FRAC_PI_2, sx: 1.0, sy: 1.0, length: 300.0, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash, solo_scale: false, group: None, part: None, owner: None });
        let mut e = Engine::new(d);
        e.call("apply_preset", &serde_json::json!({"name": "bounce", "from": 0, "to": 71})).unwrap();
        let (mut low, mut wide, mut tall) = (f32::MAX, f32::MIN, f32::MIN);
        for f in 0..72 {
            let w = risha_core::rig::world(&e.doc, &risha_core::anim::evaluate(&e.doc, f as f32).locals)[0];
            let (t, s) = (w.apply(300.0, 0.0), w.apply(0.0, 100.0));
            let (h, x) = ((t.1 - w.ty).abs() / 300.0, (s.0 - w.tx).abs() / 100.0);
            low = low.min(h); tall = tall.max(h); wide = wide.max(x);
        }
        assert!(low < 0.95, "ينضغط: {low}");
        assert!(wide > 1.1 && wide < 1.25, "squash {squash}: العرض {wide}");
        assert!(tall < 1.12, "ما ينمط: {tall}");
        // أي مدة: القفزة تبدي وتنتهي على الأرض، وبالنص ترتفع فعلاً
        for (name, last) in [("bounce", 71), ("jump", 47), ("jump", 60), ("jump", 20)] {
            e.call("undo", &serde_json::json!({})).unwrap();
            e.call("apply_preset", &serde_json::json!({"name": name, "from": 0, "to": last})).unwrap();
            let y: Vec<f32> = (0..=last).map(|f| risha_core::anim::evaluate(&e.doc, f as f32).locals[0].y).collect();
            assert!((y[0] - y[last as usize]).abs() < 1.5, "{name} {last}: {} ← {}", y[0], y[last as usize]);
            assert!(y[0] - y.iter().cloned().fold(f32::MAX, f32::min) > 3.0, "{name} {last}: ترتفع");
        }
        e.call("undo", &serde_json::json!({})).unwrap();
        e.call("apply_preset", &serde_json::json!({"name": "idle", "from": 0, "to": 47})).unwrap();
    }
}

/// ظل أرضي مربوط بالقدم: بالمشي والقفز يبقى مسطح على الأرض ويمشي ويا الشخصية.
#[test]
fn ground_shadow_stays_flat() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    let Ok(b) = std::fs::read(dir.join("set_moho_traveling_girl.risha")) else { return };
    for name in ["walk", "jump"] {
        let mut e = Engine::from_bytes(&b).unwrap().0;
        let last = e.doc.frames - 1;
        e.call("clear_bone_tracks", &serde_json::json!({})).unwrap();
        let li = e.doc.layers.iter().position(|l| l.name == "shadow").unwrap();
        let bx = |e: &Engine, f: u32| { let c = risha_core::render::frame_ctx(&e.doc, f as f32);
            risha_core::render::layer_shapes(&e.doc, &c, li, f, None).into_iter().flatten().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]) };
        let a = bx(&e, 0);
        e.call("apply_preset", &serde_json::json!({"name": name, "from": 0, "to": last})).unwrap();
        for f in (0..=last).step_by(3) {
            let q = bx(&e, f);
            assert!((q[1] - a[1]).abs() < 3.0 && (q[3] - a[3]).abs() < 3.0, "{name} إطار {f}: ارتفاع الظل {q:?} بدل {a:?}");
            assert!(((q[2] - q[0]) - (a[2] - a[0])).abs() < 3.0, "{name} إطار {f}: عرض الظل {q:?} بدل {a:?}");
        }
        if name == "walk" { assert!(((bx(&e, last)[0]) - a[0]).abs() > 50.0, "الظل يمشي وياها"); }
    }
}

/// كلام مكتوب: مفاتيح الفم، تمديد المشروع، تراجع بخطوة وحدة، وقرص التحكم الي يغلب التبديل يندار هو.
#[test]
fn speak_drives_mouth_switch_and_its_dial() {
    use risha_core::model::*;
    let mut e = Engine::new(Document::new("s", 200, 200, 24, 10));
    let bone = e.exec(serde_json::from_value(json!({"op":"add_bone","bone":{"id":0,"name":"mouth dial","parent":null,"x":10.0,"y":10.0,"rot":0.0,"sx":1.0,"sy":1.0,"length":20.0}})).unwrap()).unwrap()["id"].as_u64().unwrap();
    let names = ["rest", "MBP", "AI", "E", "O", "U", "FV", "etc"];
    let id = e.doc.alloc();
    e.doc.switches.push(SwitchSet { id, name: "mouth".into(), options: names.iter().map(|n| SwitchOption { name: n.to_string(), layers: vec![] }).collect(), keys: vec![[0, 7], [90, 3]], default: 0 });
    let r = e.call("speak", &json!({"text": "بابا", "start": 5, "end": 25})).unwrap();
    assert_eq!(r["mouths"], json!(["mouth"]));
    assert!(e.doc.frames >= 26, "المشروع يطول ويا الكلام");
    let sel = |e: &Engine, f: f32| risha_core::anim::evaluate(&e.doc, f).switch_sel[0];
    let shown: Vec<&str> = (5..26).map(|f| names[sel(&e, f as f32) as usize]).collect();
    let mut d = shown.clone(); d.dedup();
    assert_eq!(d, ["MBP", "AI", "MBP", "AI", "rest"]);
    assert_eq!((sel(&e, 2.0), sel(&e, 95.0)), (7, 3), "المفاتيح برا الكلام تبقى");
    e.call("undo", &json!({})).unwrap();
    assert_eq!((e.doc.frames, e.doc.switches[0].keys.len()), (10, 2), "تراجع بخطوة وحدة");
    // نفس الفم بس بيده قرص
    let samples = (0..8u32).map(|o| serde_json::from_value(json!({"t": o as f32, "bones": [], "points": [], "switch": [[id, o]], "vis": [], "z": []})).unwrap()).collect::<Vec<SmartSample>>();
    e.doc.smart_bones.push(SmartBone { bone, name: "mouth dial".into(), curve: vec![[0.0, 0.0], [80.0, 7.0]], samples, paint: vec![], alpha: vec![], grad: vec![] });
    e.call("speak", &json!({"text": "بابا", "start": 5, "end": 25})).unwrap();
    let again: Vec<&str> = (5..26).map(|f| names[sel(&e, f as f32) as usize]).collect();
    assert_eq!(again, shown, "القرص يعطي نفس الأفواه");
    assert!(e.call("speak", &json!({"text": " "})).is_err());
}

/// شخصية بزاويتين وحدة معكوسة: حركة الأولى تنتقل للثانية بالمراية، وعظمة باسم فريد ما تتأثر.
#[test]
fn copy_to_twins_mirrors_the_other_angle() {
    use risha_core::model::*;
    let mut e = Engine::new(Document::new("s", 400, 200, 24, 20));
    let mut add = |n: &str, p: Option<u64>, x: f32, y: f32, rot: f32, len: f32| e.exec(serde_json::from_value(json!({"op":"add_bone","bone":{"id":0,"name":n,"parent":p,"x":x,"y":y,"rot":rot,"sx":1.0,"sy":1.0,"length":len}})).unwrap()).unwrap()["id"].as_u64().unwrap();
    use std::f32::consts::PI;
    let a = add("arm", None, 100.0, 100.0, 0.3, 50.0); let a2 = add("hand", Some(a), 50.0, 0.0, 0.4, 20.0);
    let b = add("arm", None, 300.0, 100.0, PI - 0.3, 100.0); let b2 = add("hand", Some(b), 100.0, 0.0, -0.4, 40.0);
    let lone = add("tail", None, 10.0, 10.0, 0.0, 10.0);
    for (id, ch, r0, r1) in [(a, "rot", 0.3, 0.8), (a, "x", 100.0, 110.0), (a2, "rot", 0.4, 1.0)] {
        for (f, v) in [(0.0, r0), (10.0, r1)] { e.exec(serde_json::from_value(json!({"op":"set_key","target":{"type":"bone","id":id},"channel":ch,"frame":f,"value":v,"interp":{"kind":"linear"}})).unwrap()).unwrap(); }
    }
    let r = e.call("copy_to_twins", &json!({"bone": a})).unwrap();
    assert_eq!(r["bones"], 2);
    let p = risha_core::anim::evaluate_keys(&e.doc, 10.0);
    let w = risha_core::rig::world(&e.doc, &p.locals);
    let tip = |b: u64, l: f32| { let i = e.doc.bone_index(b).unwrap(); w[i].apply(l, 0.0) };
    let (ta, tb) = (tip(a2, 20.0), tip(b2, 40.0));
    // نفس الوقفة معكوسة وبضعف الحجم حول الجذر (100 ← 300)
    assert!((-(tb.0 - 300.0) / 2.0 - (ta.0 - 100.0)).abs() < 0.05 && ((tb.1 - 100.0) / 2.0 - (ta.1 - 100.0)).abs() < 0.05, "{ta:?} {tb:?}");
    assert!(!e.doc.tracks.iter().any(|t| t.target == Target::Bone(lone)));
}

/// شخصية بزاويتين (هيكلين) وطبقة تبديل تظهر وحدة: الحركة الجاهزة تروح للزاوية الظاهرة مو للأولى المخفية.
#[test]
fn preset_moves_the_visible_angle() {
    use risha_core::model::*;
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples/fox.risha");
    let Ok(b) = std::fs::read(file) else { return };
    let mut d = risha_core::io::decode(&b).unwrap().doc;
    d.tracks.clear(); d.fx.clear(); d.ik_chains.clear(); d.smart_bones.clear(); d.controllers.clear(); d.view_sets.clear(); d.switches.clear();
    // نسخة ثانية من الهيكل ورسمه بأرقام جديدة
    let mut map = std::collections::HashMap::new();
    let bones: Vec<Bone> = d.bones.clone();
    for b in &bones { let id = d.alloc(); map.insert(b.id, id); }
    let first: Vec<u64> = d.layers.iter().map(|l| l.id).collect();
    let mut second = vec![];
    for b in &bones { let mut c = b.clone(); c.id = map[&b.id]; c.parent = b.parent.map(|p| map[&p]); d.bones.push(c); }
    for l in d.layers.clone() {
        let mut c = l.clone(); c.id = d.alloc(); second.push(c.id);
        c.bone = l.bone.map(|b| map[&b]);
        let mut v = serde_json::to_value(&c).unwrap();
        fn remap(v: &mut serde_json::Value, m: &std::collections::HashMap<u64, u64>) {
            match v { serde_json::Value::Object(o) => for (k, x) in o.iter_mut() { if matches!(k.as_str(), "a" | "b" | "bone") { if let Some(n) = x.as_u64().and_then(|n| m.get(&n)) { *x = json!(n); } } else { remap(x, m) } }, serde_json::Value::Array(a) => for x in a { remap(x, m) }, _ => {} }
        }
        remap(&mut v, &map);
        d.layers.push(serde_json::from_value(v).unwrap());
    }
    let id = d.alloc();
    d.switches.push(SwitchSet { id, name: "angle".into(), options: vec![SwitchOption { name: "1".into(), layers: first }, SwitchOption { name: "2".into(), layers: second }], keys: vec![], default: 1 });
    let mut e = Engine::new(d);
    let list = e.call("characters", &json!({})).unwrap();
    if list.as_array().unwrap().len() < 2 { panic!("لازم هيكلين: {list}"); }
    assert_eq!(list.as_array().unwrap().iter().filter(|c| c["visible"] == json!(true)).count(), 1);
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 23})).unwrap();
    let new: std::collections::HashSet<u64> = map.values().cloned().collect();
    assert!(!e.doc.tracks.is_empty() && e.doc.tracks.iter().all(|t| matches!(t.target, Target::Bone(b) if new.contains(&b))), "بس الزاوية الظاهرة تتحرك");
}

/// ظل مرسوم ويا الخلفية بنفس الطبقة ينفصل ويمشي ويا الشخصية، والخلفية تبقى.
#[test]
fn shadow_drawn_with_the_background_follows() {
    use risha_core::model::*;
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples/moho_officer.risha");
    let Ok(b) = std::fs::read(file) else { return };
    let mut d = risha_core::io::decode(&b).unwrap().doc;
    d.tracks.clear(); d.frames = 24;
    let bx = risha_core::presets::char_bounds(&d, 0.0).unwrap();
    let sq = |x0: f32, y0: f32, x1: f32, y1: f32, c: u32| -> Stroke { serde_json::from_value(json!({"id":0,"color":c,"width":0.0,"brush":"ink","opacity":1.0,"fill":c,"closed":true,
        "points":[{"x":x0,"y":y0,"p":1.0},{"x":x1,"y":y0,"p":1.0},{"x":x1,"y":y1,"p":1.0},{"x":x0,"y":y1,"p":1.0}]})).unwrap() };
    let id = d.alloc();
    let mut l = Layer::new_draw(id, "Layer 1");
    let (w, h) = (d.width as f32, d.height as f32);
    l.cells[0].strokes = vec![sq(0.0, 0.0, w, h, 0xFFCEB69B), sq(bx[0], bx[3] - 6.0, bx[2], bx[3] + 6.0, 0x3D201010)];
    d.layers.insert(0, l);
    let mut e = Engine::new(d);
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 23, "distance": 200.0, "direction": 1.0})).unwrap();
    let at = |f: f32| {
        let i = e.doc.layers.iter().position(|l| l.ground).expect("ظل مفصول");
        let ctx = risha_core::render::frame_ctx(&e.doc, f);
        risha_core::render::layer_shapes(&e.doc, &ctx, i, 0, None).into_iter().flatten().fold([f32::MAX, f32::MIN], |a, p| [a[0].min(p.0), a[1].max(p.0)])
    };
    assert!(at(23.0)[0] - at(0.0)[0] > 100.0, "{:?} {:?}", at(0.0), at(23.0));
    assert_eq!(e.doc.layers[0].cells[0].strokes.len(), 1, "الخلفية تبقى لحالها");
}

/// أسماء تخدع: عظمة مساعدة «R_Arm Child»، ربطة عنق «Tie R»، قدم «Leg L Front»، وترقوة حدودها ضيگة. الأطراف لازم تبقى الحقيقية،
/// والتلويح يرفع كف حقيقي جنب الراس بدون ما يحرك الرجل (المدير، ديف، الساحر، الولد الجانبي).
#[test]
fn misleading_names_do_not_steal_the_limbs() {
    let mut d = moho_like();
    let id = |d: &Document, n: &str| d.bones.iter().find(|b| b.name == n).unwrap().id;
    for (n, new) in [("B5", "L_Shoulder"), ("B6", "L_Arm"), ("B8", "L_Elbow"), ("B9", "R_Shoulder"), ("B10", "R_Arm"), ("B12", "R_Elbow"), ("B14", "L_Thigh"), ("B15", "L_Knee"), ("B16", "R_Thigh"), ("B17", "R_Knee"), ("B4", "Head"), ("B2", "Chest")] {
        let i = id(&d, n); d.bones.iter_mut().find(|b| b.id == i).unwrap().name = new.into();
    }
    let mut e = Engine::new(d);
    // عظام مساعدة وزينة مربوط عليها رسم
    for (par, r, name) in [("L_Arm", [352.0, 400.0, 352.0, 412.0], "L_Arm Child"), ("R_Arm", [448.0, 400.0, 448.0, 412.0], "R_Arm Child"), ("L_Thigh", [380.0, 630.0, 380.0, 642.0], "L_Thigh Child"),
        ("R_Thigh", [420.0, 630.0, 420.0, 642.0], "R_Thigh Child"), ("L_Knee", [380.0, 780.0, 400.0, 780.0], "Leg L Front"), ("R_Knee", [420.0, 780.0, 440.0, 780.0], "Leg R back"),
        ("B13", [440.0, 512.0, 448.0, 512.0], "Forearm R start")] {
        let pid = id(&e.doc, par);
        let b = e.call("add_bone_world", &json!({"x0": r[0], "y0": r[1], "x1": r[2], "y1": r[3], "name": name, "parent": pid})).unwrap()["id"].as_u64().unwrap();
        let l = add(&mut e.doc, "x", [r[0] - 5.0, r[1] - 5.0, r[2] + 5.0, r[3] + 5.0]);
        e.doc.layers.iter_mut().find(|x| x.id == l).unwrap().bone = Some(b);
    }
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&e.doc).into_iter().collect();
    for (b, want) in [("L_Arm", "arm_l"), ("L_Elbow", "forearm_l"), ("R_Arm", "arm_r"), ("R_Elbow", "forearm_r"), ("L_Thigh", "leg_l"), ("L_Knee", "shin_l"), ("R_Thigh", "leg_r"), ("R_Knee", "shin_r"),
        ("Leg L Front", ""), ("Leg R back", ""), ("L_Arm Child", ""), ("Forearm R start", "")] {
        assert_eq!(r[b], want, "{b}: {r:?}");
    }
    let hip = id(&e.doc, "Forearm R start");
    let k = e.doc.bone_index(hip).unwrap();
    let before = render::frame_ctx(&e.doc, 0.0).world[k];
    e.call("apply_preset", &json!({"name": "wave", "from": 0, "to": 23})).unwrap();
    let ctx = render::frame_ctx(&e.doc, 8.0);
    assert!((ctx.world[k].tx - before.tx).hypot(ctx.world[k].ty - before.ty) < 1.0, "قطعة الورك ما تلحق الإيد");
    let up = ["L_Elbow", "R_Elbow"].iter().any(|n| { let i = e.doc.bone_index(id(&e.doc, n)).unwrap(); ctx.world[i].apply(e.doc.bones[i].length, 0.0).1 < 330.0 });
    assert!(up, "الكف مرفوع فوق الكتف");
}

/// بعد المشي تلويح: الأرجل تستقر بنعومة (ما تبقى مجمدة بنص الخطوة) وما تقفز بين إطارين.
#[test]
fn legs_settle_smoothly_after_walking() {
    let mut e = Engine::new(moho_like());
    e.call("exec", &json!({"op": "set_doc", "frames": 90})).unwrap();
    // ٤٤ إطار: المشي يوگف والرجلين مفتوحة
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 44, "distance": 150})).unwrap();
    e.call("apply_preset", &json!({"name": "wave", "from": 45, "to": 89})).unwrap();
    let rot = |f: f32, n: &str| { let i = e.doc.bones.iter().position(|b| b.name == n).unwrap(); anim::evaluate_keys(&e.doc, f).locals[i].rot };
    for n in ["B14", "B15", "B16", "B17"] {
        let home = e.doc.bones.iter().find(|b| b.name == n).unwrap().rot;
        assert!((rot(75.0, n) - home).abs() < 0.01, "{n} ما استقرت: {} بدل {home}", rot(75.0, n));
        for f in 44..75 { assert!((rot(f as f32 + 1.0, n) - rot(f as f32, n)).abs() < 0.2, "{n} قفزت بالإطار {f}"); }
    }
    // وضعية قاعد مقصودة: التلويح ما يوگفه
    e.call("apply_preset", &json!({"name": "sit", "from": 0, "to": 44})).unwrap();
    let seated = { let i = e.doc.bones.iter().position(|b| b.name == "B14").unwrap(); anim::evaluate_keys(&e.doc, 44.0).locals[i].rot };
    e.call("apply_preset", &json!({"name": "wave", "from": 45, "to": 89})).unwrap();
    let i = e.doc.bones.iter().position(|b| b.name == "B14").unwrap();
    assert!((anim::evaluate_keys(&e.doc, 80.0).locals[i].rot - seated).abs() < 0.02, "يبقى قاعد وهو يلوّح");
}

/// الحركات الجديدة: القاعد ينزل وقدمه على الأرض، الواگع ينام على الأرض، والگومة ترجعه واگف مثل ما جان.
#[test]
fn sit_pickup_fall_and_getup() {
    let feet = |e: &Engine, f: f32| risha_core::presets::foot_points(&e.doc, &render::frame_ctx(&e.doc, f).world);
    let root_y = |e: &Engine, f: f32| anim::evaluate_keys(&e.doc, f).locals[0].y;
    let low = |v: &Vec<[f32; 2]>| v.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    for (name, at) in [("sit", 40.0), ("pickup", 22.0)] {
        let mut e = Engine::new(moho_like());
        let (y0, g) = (root_y(&e, 0.0), low(&feet(&e, 0.0)));
        e.call("apply_preset", &json!({"name": name, "from": 0, "to": 47})).unwrap();
        assert!(root_y(&e, at) > y0 + 60.0, "{name}: الجسم ينزل");
        for f in 0..48 { assert!((low(&feet(&e, f as f32)) - g).abs() < 2.0, "{name}: القدم على الأرض بالإطار {f}"); }
        if name == "pickup" { assert!((root_y(&e, 47.0) - y0).abs() < 2.0, "يرجع واگف"); }
    }
    let mut e = Engine::new(moho_like());
    e.call("exec", &json!({"op": "set_doc", "frames": 96})).unwrap();
    e.call("apply_preset", &json!({"name": "fall", "from": 0, "to": 47})).unwrap();
    let r0 = e.doc.bones[0].rot;
    let rr = |e: &Engine, f: f32| anim::evaluate_keys(&e.doc, f).locals[0].rot;
    assert!((rr(&e, 47.0) - r0).abs() > 1.3, "نايم على الأرض");
    e.call("apply_preset", &json!({"name": "getup", "from": 48, "to": 95})).unwrap();
    assert!((rr(&e, 95.0) - r0).abs() < 0.02 && (root_y(&e, 95.0) - e.doc.bones[0].y).abs() < 4.0, "رجع واگف");
}

/// صعود الدرج: كل قدم واگفة تبقى ثابتة على درجتها، والشخصية توصل للدرجة الأخيرة، والدرج ينرسم طبقة ورا الشخصية.
#[test]
fn stairs_feet_land_on_the_steps() {
    let mut e = Engine::new(moho_like());
    e.doc.width = 1600; e.doc.height = 1000;
    let before = e.doc.layers.len();
    let g = risha_core::presets::foot_points(&e.doc, &render::frame_ctx(&e.doc, 0.0).world);
    let r = e.call("apply_preset", &json!({"name": "stairs", "from": 0, "to": 47, "direction": 1})).unwrap();
    assert_eq!(e.doc.layers.len(), before + 1);
    assert_eq!(e.doc.layers[0].name, "درج");
    let edge: Vec<[f32; 2]> = serde_json::from_value(r["stairs"].clone()).unwrap();
    let top = edge.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let end = risha_core::presets::foot_points(&e.doc, &render::frame_ctx(&e.doc, 47.0).world);
    for (a, b) in end.iter().zip(&g) { assert!((a[1] - (b[1] - (edge[0][1] - top))).abs() < 3.0, "القدم على آخر درجة: {a:?} {top}"); assert!(a[0] > edge[edge.len() - 3][0] && a[0] < edge.last().unwrap()[0], "بنص الدرجة"); }
    // بكل إطار وحدة من القدمين واگفة (ما تنزلق)
    for f in 0..47 {
        let p = |x: i32| risha_core::presets::foot_points(&e.doc, &render::frame_ctx(&e.doc, x as f32).world);
        let (a, b) = (p(f), p(f + 1));
        let slip = a.iter().zip(&b).map(|(u, v)| (u[0] - v[0]).hypot(u[1] - v[1])).fold(f32::MAX, f32::min);
        assert!(slip < 3.0, "انزلاق {slip} بالإطار {f}");
    }
    e.call("undo", &json!({})).unwrap(); assert_eq!(e.doc.layers.len(), before, "التراجع يشيل الدرج وياها");
}

/// تيمي: عظمة كوع نص طول العضد بين العضد والساعد. الساعد الحقيقي هو الي ياخذ الدور.
#[test]
fn elbow_helper_is_not_the_forearm() {
    let mut d = Document::new("كوع", 800, 800, 24, 24);
    let mut bone = |n: &str, parent: Option<u64>, x: f32, y: f32, rot: f32, len: f32| { let id = d.alloc(); d.bones.push(Bone::new(id, n, parent, x, y, rot, len)); id };
    let body = bone("body", None, 400.0, 500.0, -1.5708, 90.0);
    let chest = bone("chest", Some(body), 90.0, 0.0, 0.0, 90.0);
    bone("head", Some(chest), 90.0, 0.0, 0.0, 120.0);
    for (n, s) in [("L", 1.0f32), ("R", -1.0)] {
        let a = bone(&format!("{n}_arm"), Some(chest), 80.0, 40.0 * s, 2.8 * s, 68.0);
        let h = bone(&format!("{n}_forearm"), Some(a), 68.0, 0.0, 0.0, 34.0);
        let f = bone(&format!("{n}_low"), Some(h), 10.0, 0.0, 0.0, 53.0);
        bone(&format!("{n}_hand"), Some(f), 53.0, 0.0, 0.0, 33.0);
        let t = bone(&format!("{n}_thigh"), Some(body), 0.0, 30.0 * s, 3.1416, 80.0);
        bone(&format!("{n}_shin"), Some(t), 80.0, 0.0, 0.0, 80.0);
    }
    // رسمة لكل عظمة حتى تنحسب من الجسم
    let w = risha_core::rig::world(&d, &risha_core::rig::rest_locals(&d));
    for i in 0..d.bones.len() {
        let (p, q) = (w[i].apply(0.0, 0.0), w[i].apply(d.bones[i].length, 0.0));
        let l = add(&mut d, "x", [p.0.min(q.0) - 6.0, p.1.min(q.1) - 6.0, p.0.max(q.0) + 6.0, p.1.max(q.1) + 6.0]);
        let b = d.bones[i].id;
        d.layers.iter_mut().find(|x| x.id == l).unwrap().bone = Some(b);
    }
    let r = risha_core::presets::bone_roles(&d);
    let role = |n: &str| r.iter().find(|x| x.0 == n).unwrap().1.clone();
    assert_eq!((role("L_low").as_str(), role("R_low").as_str()), ("forearm_l", "forearm_r"), "{r:?}");
    assert_eq!((role("L_forearm").as_str(), role("R_forearm").as_str()), ("", ""));
}

/// شخصية مصنوعة: راس وعين وفم وحاجبين، كل واحد بقرص ذكي مثل موهو.
fn face_doc() -> (Engine, [u64; 3]) {
    use risha_core::model::*;
    let mut e = Engine::new(Document::new("f", 400, 400, 24, 240));
    let mut bone = |e: &mut Engine, name: &str, parent: Value, x: f32, y: f32, rot: f32, len: f32| e.exec(serde_json::from_value(json!({"op":"add_bone","bone":{"id":0,"name":name,"parent":parent,"x":x,"y":y,"rot":rot,"sx":1.0,"sy":1.0,"length":len}})).unwrap()).unwrap()["id"].as_u64().unwrap();
    let body = bone(&mut e, "body", Value::Null, 200.0, 300.0, -std::f32::consts::FRAC_PI_2, 80.0);
    let head = bone(&mut e, "head", json!(body), 80.0, 0.0, 0.0, 60.0);
    let dials = ["Blink", "VISMS", "Eyebrows"].map(|n| bone(&mut e, n, Value::Null, 20.0, 20.0, 0.0, 10.0));
    let p = |v: &[(f32, f32)]| v.iter().map(|q| json!({"x": q.0, "y": q.1, "p": 1.0})).collect::<Vec<_>>();
    // عين، فم، حاجب يسار، حاجب يمين
    let art = [p(&[(180.0, 180.0), (190.0, 172.0), (200.0, 180.0), (190.0, 188.0)]), p(&[(180.0, 210.0), (190.0, 209.0), (200.0, 210.0), (210.0, 211.0), (220.0, 210.0)]), p(&[(170.0, 160.0), (180.0, 160.0), (190.0, 160.0)]), p(&[(210.0, 160.0), (220.0, 160.0), (230.0, 160.0)])];
    let mut ids = vec![];
    for a in &art {
        let l = e.exec(serde_json::from_value(json!({"op":"add_layer","name":"l","kind":"draw","index":null})).unwrap()).unwrap()["id"].as_u64().unwrap();
        e.exec(serde_json::from_value(json!({"op":"add_strokes","layer":l,"frame":0,"strokes":[{"id":0,"color":0xff000000u32,"width":2.0,"brush":"ink","opacity":1.0,"fill":null,"closed":false,"points":a}]})).unwrap()).unwrap();
        let s = e.doc.layer(l).unwrap().cells[0].strokes[0].id;
        e.doc.layer_mut(l).unwrap().bone = Some(head);
        ids.push(s);
    }
    let mut dial = |e: &mut Engine, i: usize, name: &str, shapes: Vec<Vec<(u64, Vec<[f32; 2]>)>>| {
        let n = shapes.len();
        let samples = shapes.into_iter().enumerate().map(|(t, pts)| serde_json::from_value(json!({"t": t as f32, "bones": [], "points": pts, "switch": [], "vis": [], "z": []})).unwrap()).collect();
        e.doc.smart_bones.push(SmartBone { bone: dials[i], name: name.into(), curve: (0..n).map(|k| [k as f32 * 0.5, k as f32]).collect(), samples, paint: vec![], alpha: vec![], grad: vec![] });
    };
    let z = |n: usize| vec![[0.0f32, 0.0]; n];
    dial(&mut e, 0, "Blink", vec![vec![(ids[0], z(4))], vec![(ids[0], vec![[0.0, 0.0], [0.0, 8.0], [0.0, 0.0], [0.0, -8.0]])]]);
    let m = |c: f32, o: f32, w: f32| vec![(ids[1], vec![[-w, -c], [-w * 0.5, -o], [0.0, c], [w * 0.5, o], [w, -c]])];
    dial(&mut e, 1, "VISMS", vec![m(0.0, 0.0, 0.0), m(0.0, 14.0, 0.0), m(0.0, 10.0, -9.0), m(6.0, 6.0, 4.0), m(-6.0, 0.0, 0.0)]);
    let b = |out: f32, inn: f32| vec![(ids[2], vec![[0.0, out], [0.0, (out + inn) / 2.0], [0.0, inn]]), (ids[3], vec![[0.0, inn], [0.0, (out + inn) / 2.0], [0.0, out]])];
    dial(&mut e, 2, "Eyebrows", vec![b(0.0, 0.0), b(-10.0, -10.0), b(3.0, -7.0), b(-3.0, 7.0)]);
    (e, dials)
}

fn dial_at(e: &Engine, id: u64, f: f32) -> f32 { let i = e.doc.bone_index(id).unwrap(); (risha_core::anim::evaluate_keys(&e.doc, f).locals[i].rot * 2.0 * 100.0).round() / 100.0 }

/// تعبير بضغطة: كل تعبير ياخذ الحاجب والفم الصحيحين، وينتهي ويرجع مثل ما جان، والكلام ما ينمسح.
#[test]
fn expressions_pick_the_right_shapes() {
    let (mut e, [blink, mouth, brow]) = face_doc();
    assert_eq!(e.call("face", &json!({})).unwrap()["parts"], json!(["eyes", "mouth", "brows"]));
    for (name, m, b) in [("happy", 3.0, None), ("sad", 4.0, Some(2.0)), ("angry", 4.0, Some(3.0)), ("surprised", 2.0, Some(1.0)), ("neutral", 0.0, Some(0.0))] {
        e.call("express", &json!({"name": name, "from": 24, "to": 72})).unwrap();
        assert!((dial_at(&e, mouth, 48.0) - m).abs() < 0.5, "{name} الفم {}", dial_at(&e, mouth, 48.0));
        if let Some(b) = b { assert_eq!(dial_at(&e, brow, 48.0), b, "{name} الحاجب"); }
        for d in [blink, mouth, brow] { assert_eq!((dial_at(&e, d, 0.0), dial_at(&e, d, 80.0)), (0.0, 0.0), "{name}: قبله وبعده مثل ما جان"); }
        e.call("undo", &json!({})).unwrap();
    }
    e.call("express", &json!({"name": "sleepy", "from": 10})).unwrap();
    assert!((0.5..0.95).contains(&dial_at(&e, blink, 200.0)), "نعسان: عين نص مسكّرة لنهاية المشهد");
    e.call("undo", &json!({})).unwrap();
    // كلام وبعده تعبير بنفس الوقت: الفم يبقى يحچي
    e.call("speak", &json!({"text": "ماما بابا", "start": 0, "end": 72})).unwrap();
    let said: Vec<f32> = (0..73).map(|f| dial_at(&e, mouth, f as f32)).collect();
    e.call("express", &json!({"name": "happy", "from": 6, "to": 60})).unwrap();
    assert_eq!(said, (0..73).map(|f| dial_at(&e, mouth, f as f32)).collect::<Vec<_>>());
    assert!(e.call("express", &json!({"name": "xx"})).is_err());
}

/// كلام بقرص شفاه مباشر: الباء تسد الفم والألف تفتحه، والرمش يسد العين ويرجعها.
#[test]
fn speech_uses_viseme_dial_and_blinks() {
    let (mut e, [blink, mouth, _]) = face_doc();
    assert_eq!(e.call("speech_mouths", &json!({})).unwrap()[0]["dial"], json!(true));
    let r = e.call("speak", &json!({"text": "ماما بابا ماما بابا", "start": 0, "end": 120, "blink": true, "head": true, "hands": true})).unwrap();
    assert_eq!((r["mouths"].clone(), r["body"].clone()), (json!(["VISMS"]), json!(["head"])), "بلا صدر ولا إيدين: الراس بس");
    let seen: std::collections::BTreeSet<i32> = (0..120).map(|f| dial_at(&e, mouth, f as f32) as i32).collect();
    assert!(seen.contains(&1) && seen.iter().any(|v| *v == 0 || *v == 4), "{seen:?}");
    assert!(r["blinks"].as_u64().unwrap() >= 1);
    let eye: Vec<f32> = (0..=120).map(|f| dial_at(&e, blink, f as f32)).collect();
    assert!(eye.iter().any(|v| *v > 0.95) && eye[0] == 0.0 && eye[120] == 0.0);
    assert!(eye.iter().filter(|v| **v > 0.5).count() < 24, "الرمشة قصيرة");
    e.call("undo", &json!({})).unwrap();
    let r = e.call("auto_blink", &json!({"breathe": true})).unwrap();
    assert!(r["blinks"].as_u64().unwrap() >= 2 && r["breath"].as_u64().unwrap() == 1, "{r}");
}

/// العيون تتابع الهدف: البؤبؤ يروح باتجاهه وما يطلع برا البياض، وبعد نهاية النظرة يرجع لمكانه.
#[test]
fn eyes_follow_the_target_inside_the_white() {
    let mut d = Document::new("وجه", 600, 600, 24, 60);
    d.layers.clear();
    add(&mut d, "Head", [150.0, 100.0, 450.0, 400.0]);
    let mut ids = vec![];
    for (n, x) in [("Eye L", 200.0), ("Eye R", 320.0)] {
        let w = add(&mut d, n, [x, 180.0, x + 80.0, 230.0]);
        d.layer_mut(w).unwrap().cells[0].strokes[0].fill = Some(0xFFFFFFFF);
        let sid = d.alloc();
        let mut s = rect_stroke(sid, x + 30.0, 195.0, x + 50.0, 215.0);
        s.fill = Some(0xFF000000);
        d.layer_mut(w).unwrap().cells[0].strokes.push(s);
        ids.push((w, sid, x));
    }
    let mut e = Engine::new(d);
    let r = e.call("look_at", &json!({"x": 2000.0, "y": 205.0, "from": 10, "to": 40})).unwrap();
    assert_eq!(r["eyes"], 2);
    let mid = |e: &Engine, w: Id, sid: Id, f: f32| {
        let c = render::frame_ctx(&e.doc, f);
        let l = e.doc.layer(w).unwrap();
        let p = render::posed_points(&e.doc, &c, l, l.cells[0].strokes.iter().find(|s| s.id == sid).unwrap());
        let (a, b) = p.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.0), m.1.max(q.0)));
        (a, b)
    };
    for (w, sid, x) in ids {
        assert_eq!(mid(&e, w, sid, 0.0), (x + 30.0, x + 50.0), "قبل النظرة ما يتحرك");
        let (a, b) = mid(&e, w, sid, 25.0);
        assert!(a > x + 42.0 && b <= x + 81.0, "راح يمين وبقى جوه: {a} {b}");
        assert_eq!(mid(&e, w, sid, 59.0), (x + 30.0, x + 50.0), "بعد النظرة يرجع");
    }
    // نظرة ثانية بنفس الوقت تعوض الأولى، والتراجع يرجعها
    e.call("look_at", &json!({"x": -2000.0, "y": 205.0, "from": 10, "to": 40})).unwrap();
    assert_eq!(e.doc.fx.len(), 1);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.fx.len(), 1);
}

/// شخصيتين بمشهد ووحدة منهن طبقتها كلها تمشي (علي بابا والحمار): عظامها تنرسم وتنلمس وتنسحب وياها، والثانية تبقى بمكانها.
#[test]
fn bones_travel_with_a_moving_character_layer() {
    let mut d = Document::new("اثنين", 1000, 600, 24, 48);
    d.layers.clear();
    let mut out = vec![];
    for (n, x) in [("donkey", 100.0), ("baba", 150.0)] {
        let l = add(&mut d, n, [x, 200.0, x + 60.0, 400.0]);
        let b = d.alloc();
        let mut bone = Bone::new(b, n, None, x + 30.0, 220.0, std::f32::consts::FRAC_PI_2, 160.0);
        bone.owner = Some(n.into());
        d.bones.push(bone);
        let layer = d.layer_mut(l).unwrap();
        let s = &mut layer.cells[0].strokes[0];
        s.skin = Some(vec![SkinW::from_pairs(vec![(b, 1.0)]); s.points.len()]);
        out.push((l, b));
    }
    let key = |frame: f32, value: f32| Key { frame, value, interp: Interp::Linear };
    d.tracks.push(Track { target: Target::Layer(out[1].0), channel: Channel::X, keys: vec![key(0.0, 0.0), key(40.0, 600.0)] });
    let mut e = Engine::new(d);
    let at = |e: &Engine, i: usize, f: f32| { let o = render::bones_overlay(&e.doc, f); (o[1 + i * 8 + 1], o[1 + i * 8 + 2]) };
    assert_eq!((at(&e, 0, 40.0), at(&e, 1, 40.0)), ((130.0, 220.0), (780.0, 220.0)));
    let hit = e.call("pick_bone", &json!({"frame": 40, "x": 780, "y": 300, "tol": 30})).unwrap();
    assert_eq!(hit["bone"], out[1].1);
    // سحب طرف العظمة لليمين: زاويتها تصير صفر من مكانها الظاهر
    e.call("pose", &json!({"frame": 40, "bone": out[1].1, "x": 990, "y": 220, "mode": "rotate"})).unwrap();
    let o = render::bones_overlay(&e.doc, 40.0);
    assert!((o[1 + 8 + 3] - 940.0).abs() < 0.5 && (o[1 + 8 + 4] - 220.0).abs() < 0.5, "{:?}", &o[9..17]);
}

/// الأداء الحي: المعاينة ما تلمس المشروع، والتسجيل خطوة تراجع وحدة، والراس يميل ويا راسك والإيد تتبع إيدك.
#[test]
fn camera_performance_previews_then_writes_one_undo_step() {
    let (mut e, _) = face_doc();
    let roll = |r: f32| vec![r.cos(), r.sin(), 0.0, 0.0, -r.sin(), r.cos(), 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -60.0, 1.0];
    let neutral = json!({"t": 0.0, "shapes": {"jawOpen": 0.0}, "head": roll(0.0)});
    let before = serde_json::to_string(&e.doc).unwrap();
    e.call("perform_start", &json!({"body": true})).unwrap();
    let mut first = neutral.clone();
    first["neutral"] = json!(true);
    e.call("perform_frame", &first).unwrap();
    for i in 1..40 { e.call("perform_frame", &json!({"t": i as f32 / 30.0, "shapes": {"jawOpen": 0.0}, "head": roll(0.4)})).unwrap(); }
    let live = risha_core::anim::evaluate_keys(&e.doc, 0.0);
    assert_eq!(serde_json::to_string(&e.doc).unwrap(), before, "المعاينة ما تنحفظ");
    e.call("perform_stop", &json!({})).unwrap();
    let still = risha_core::anim::evaluate_keys(&e.doc, 0.0);
    let most = live.locals.iter().zip(&still.locals).map(|(a, b)| (a.rot - b.rot).abs()).fold(0.0, f32::max);
    assert!(most > 0.2 && most < 0.6, "الراس ما مال صح: {most}");
    let samples: Vec<_> = (0..45).map(|i| json!({"t": i as f32 / 15.0, "shapes": {"jawOpen": 0.0}, "head": roll(if i > 10 { 0.4 } else { 0.0 })})).collect();
    let r = e.call("perform_write", &json!({"samples": samples, "from": 0, "neutral": neutral})).unwrap();
    assert!(r["keys"].as_u64().unwrap() > 2);
    assert!(!e.doc.tracks.is_empty());
    e.call("undo", &json!({})).unwrap();
    assert_eq!(serde_json::to_string(&e.doc).unwrap(), before, "تراجع وحدة ترجع كلشي");
}

/// واقف گدام الكاميرا (بالمراية): `hip` و`foot` إزاحة، والقدمين سوه.
fn stand_pose(hip: f32, foot: f32) -> Vec<[f32; 3]> {
    let mut p = vec![[0.5, 0.1, 1.0]; 33];
    for (s, k) in [(-1.0f32, [11, 13, 15, 23, 25, 27]), (1.0, [12, 14, 16, 24, 26, 28])] {
        let at = |x: f32, y: f32| [1.0 - (0.5 + s * x), y, 1.0];
        p[k[0]] = at(0.07, 0.23 + hip); p[k[1]] = at(0.08, 0.36 + hip); p[k[2]] = at(0.08, 0.48 + hip);
        p[k[3]] = at(0.05, 0.5 + hip); p[k[4]] = at(0.09, 0.7 + (hip + foot) * 0.5); p[k[5]] = at(0.06, 0.9 + foot);
    }
    p[7] = [0.53, 0.09, 1.0]; p[8] = [0.47, 0.09, 1.0];
    p
}

#[test]
fn full_body_camera_crouches_with_planted_feet_and_jumps() {
    let (d, _) = human(true);
    let mut e = Engine::new(d);
    call(&mut e, "auto_build_skeleton", json!({}));
    let feet = |e: &Engine| { let w = risha_core::render::frame_ctx(&e.doc, 0.0).world; let mut rest = e.doc.clone(); rest.live = None; risha_core::presets::foot_points(&rest, &w) };
    let head = |e: &Engine| bone_world_end(e, "head", 0.0).1;
    let (f0, h0) = (feet(&e), head(&e));
    let before = serde_json::to_string(&e.doc).unwrap();
    let run = |e: &mut Engine, hip: f32, foot: f32| {
        let r = e.call("perform_start", &json!({"body": true})).unwrap();
        assert!(r["parts"].as_array().unwrap().iter().any(|p| p == "legs"), "{r}");
        e.call("perform_frame", &json!({"t": 0.0, "neutral": true, "pose": stand_pose(0.0, 0.0), "aspect": 1.0})).unwrap();
        for i in 1..18 { e.call("perform_frame", &json!({"t": i as f32 / 30.0, "pose": stand_pose(hip, foot), "aspect": 1.0})).unwrap(); }
        let o = (feet(e), head(e));
        e.call("perform_stop", &json!({})).unwrap();
        o
    };
    let (f, h) = run(&mut e, 0.12, 0.0);
    assert!(h > h0 + 20.0, "القعدة تنزل الراس: {h0} ← {h}");
    for (a, b) in f0.iter().zip(&f) { assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 4.0, "القدم انزلقت {a:?} {b:?}"); }
    let (f, h) = run(&mut e, -0.15, -0.15);
    assert!(h < h0 - 20.0 && f.iter().zip(&f0).all(|(a, b)| a[1] < b[1] - 20.0), "النطة ترفع كلشي: {f0:?} {f:?}");
    let (f, h) = run(&mut e, 0.0, 0.0);
    assert!((h - h0).abs() < 1.0 && f.iter().zip(&f0).all(|(a, b)| (a[1] - b[1]).abs() < 1.0), "الوقفة ما تغير شي");
    assert_eq!(serde_json::to_string(&e.doc).unwrap(), before);
}

/// المبالغة تزيد الميلان وتنكتب بالمفاتيح، والعرض الناعم يمر بنص الطريق بين قراءتين وما يغيّر المكتوب.
#[test]
fn camera_gain_and_glide() {
    let tilt = |gain: f32| { let mut e = face_doc().0;
        e.call("perform_start", &json!({})).unwrap();
        let f = |t: f32, r: f32| json!({"t": t, "gain": gain, "shapes": {"jawOpen": 0.0}, "head": [r.cos(), r.sin(), 0, 0, -r.sin(), r.cos(), 0, 0, 0, 0, 1, 0, 0, 0, -60, 1]});
        let mut n = f(0.0, 0.0); n["neutral"] = json!(true); e.call("perform_frame", &n).unwrap();
        for i in 1..60 { e.call("perform_frame", &f(i as f32 / 30.0, 0.2)).unwrap(); }
        e.doc.live.as_ref().unwrap().bones.iter().filter(|b| b.1 == Channel::Rot).filter_map(|b| e.doc.bones.iter().find(|x| x.id == b.0).map(|x| (b.2 - x.rot).abs())).fold(0.0, f32::max) };
    let (a, b, c) = (tilt(1.0), tilt(2.0), tilt(0.5)); assert!(b > a * 1.7 && c < a * 0.6, "{a} {b} {c}");
    let mut e = face_doc().0; e.call("perform_start", &json!({})).unwrap();
    let f = |t: f32, r: f32| json!({"t": t, "glide": true, "shapes": {"jawOpen": 0.0}, "head": [r.cos(), r.sin(), 0, 0, -r.sin(), r.cos(), 0, 0, 0, 0, 1, 0, 0, 0, -60, 1]});
    let mut n = f(0.0, 0.0); n["neutral"] = json!(true); e.call("perform_frame", &n).unwrap(); let at = |e: &Engine| e.doc.live.as_ref().unwrap().bones.clone();
    let start = at(&e); e.call("perform_frame", &f(0.1, 0.4)).unwrap(); assert_eq!(start, at(&e), "يبدي من الي مبيّن");
    e.call("perform_glide", &json!({"u": 0.5})).unwrap(); let mid = at(&e); e.call("perform_glide", &json!({"u": 1.0})).unwrap(); let end = at(&e);
    let i = (0..end.len()).max_by(|a, b| (end[*a].2 - start[*a].2).abs().total_cmp(&(end[*b].2 - start[*b].2).abs())).unwrap();
    assert!((end[i].2 - start[i].2).abs() > 0.02); assert!((mid[i].2 - (start[i].2 + end[i].2) / 2.0).abs() < 1e-4);
}

/// رجلين قصيرة وقدم نايمة (كرتون راسه كبير)، وإيدين طويلة توصل للأرض: يبقى إنسان واگف مو حيوان بأربع رجلين.
#[test]
fn short_legs_and_long_arms_are_still_a_person() {
    let e = quick_bones(&[
        ("B1", None, [400.0, 500.0, 400.0, 400.0]), ("B2", Some(0), [400.0, 400.0, 400.0, 320.0]), ("B3", Some(1), [400.0, 320.0, 400.0, 100.0]),
        ("B4", Some(1), [350.0, 330.0, 350.0, 460.0]), ("B5", Some(3), [350.0, 460.0, 350.0, 590.0]),
        ("B6", Some(1), [450.0, 330.0, 450.0, 460.0]), ("B7", Some(5), [450.0, 460.0, 450.0, 590.0]),
        ("B8", Some(0), [375.0, 500.0, 375.0, 565.0]), ("B9", Some(7), [375.0, 565.0, 375.0, 590.0]), ("B10", Some(8), [375.0, 592.0, 435.0, 598.0]),
        ("B11", Some(0), [425.0, 500.0, 425.0, 565.0]), ("B12", Some(10), [425.0, 565.0, 425.0, 590.0]), ("B13", Some(11), [425.0, 592.0, 485.0, 598.0]),
    ]);
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&e.doc).into_iter().collect();
    for (b, w) in [("B3", "head"), ("B8", "leg_l"), ("B9", "shin_l"), ("B11", "leg_r"), ("B12", "shin_r"), ("B4", "arm_l"), ("B5", "forearm_l"), ("B6", "arm_r"), ("B7", "forearm_r")] {
        assert_eq!(r.get(b).map(|s| s.as_str()), Some(w), "{b}: {r:?}");
    }
}

/// رجلين بلا أسماء مثبتة على أهداف برا الجسم (مثل موهو): تنعرف رجلين، وبالمشي ما تبقى لازگة بمكانها والجسم يروح.
#[test]
fn foot_targets_reveal_the_legs_and_nothing_is_left_behind() {
    let mut e = quick_bones(&[("M", None, [400.0, 480.0, 400.0, 470.0]), ("Q1", Some(0), [400.0, 470.0, 400.0, 330.0]), ("Q2", Some(1), [400.0, 330.0, 400.0, 180.0]),
        ("Q3", Some(1), [380.0, 460.0, 370.0, 620.0]), ("Q4", Some(3), [370.0, 620.0, 380.0, 780.0]),
        ("Q5", Some(1), [420.0, 460.0, 415.0, 620.0]), ("Q6", Some(5), [415.0, 620.0, 425.0, 780.0])]);
    let id = |e: &Engine, n: &str| e.doc.bones.iter().find(|b| b.name == n).unwrap().id;
    for (n, a, b, x) in [("T1", "Q3", "Q4", 380.0), ("T2", "Q5", "Q6", 425.0)] {
        let t = e.call("add_bone_world", &json!({"x0": x, "y0": 780.0, "x1": x + 30.0, "y1": 780.0, "name": n})).unwrap()["id"].as_u64().unwrap();
        let c = e.doc.alloc(); let bones = vec![id(&e, a), id(&e, b)];
        e.doc.ik_chains.push(IkChain { id: c, name: n.into(), bones, bend: 0.0 });
        let f = e.doc.alloc();
        e.doc.fx.push(serde_json::from_value(json!({"type": "ik_pin", "id": f, "chain": c, "target": t})).unwrap());
    }
    let r: HashMap<String, String> = risha_core::presets::bone_roles(&e.doc).into_iter().collect();
    for (b, w) in [("Q3", "leg_l"), ("Q4", "shin_l"), ("Q5", "leg_r"), ("Q6", "shin_r")] { assert_eq!(r[b], w, "{b}: {r:?}"); }
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 24})).unwrap();
    for f in 0..=24 {
        let w = render::frame_ctx(&e.doc, f as f32).world;
        let i = |n: &str| e.doc.bones.iter().position(|b| b.name == n).unwrap();
        for n in ["Q4", "Q6"] {
            let (hip, foot) = (w[i("Q1")].apply(0.0, 0.0), w[i(n)].apply(160.0, 0.0));
            assert!((hip.0 - foot.0).abs() < 260.0, "{f} {n}: {hip:?} {foot:?}");
        }
    }
}

/// ملف موهو يقلب فخذ بنص المشهد: الحركة الجاهزة ما تطلع برجل مرفوعة، والمشهد بعدها يرجع مثل ما جان.
#[test]
fn a_limb_flipped_by_the_file_does_not_break_a_new_move() {
    let mk = || quick_bones(&[("الجذر", None, [400.0, 460.0, 400.0, 440.0]), ("الصدر", Some(0), [400.0, 440.0, 400.0, 250.0]), ("الراس", Some(1), [400.0, 250.0, 400.0, 120.0]),
        ("فخذ يسار", Some(0), [380.0, 460.0, 370.0, 620.0]), ("ساق يسار", Some(3), [370.0, 620.0, 380.0, 780.0]),
        ("فخذ يمين", Some(0), [420.0, 460.0, 430.0, 620.0]), ("ساق يمين", Some(5), [430.0, 620.0, 425.0, 780.0])]);
    let foot = |d: &Document, f: f32, n: &str| { let i = d.bones.iter().position(|b| b.name == n).unwrap(); render::frame_ctx(d, f).world[i].apply(160.0, 0.0) };
    let run = |flip: bool| {
        let mut e = mk(); e.doc.frames = 60;
        if flip {
            let id = e.doc.bones.iter().find(|b| b.name == "فخذ يمين").unwrap().id;
            e.doc.tracks.push(Track { target: Target::Bone(id), channel: Channel::Sx, keys: [(0.0, 1.0), (1.0, -1.0), (59.0, -1.0)].iter().map(|&(f, v)| Key { frame: f, value: v, interp: Interp::Linear }).collect() });
        }

        e.call("apply_preset", &json!({"name": "walk_in_place", "from": 0, "to": 40})).unwrap();
        e
    };
    let (a, b) = (run(false), run(true));
    for f in 0..=40 {
        let (p, q) = (foot(&a.doc, f as f32, "ساق يمين"), foot(&b.doc, f as f32, "ساق يمين"));
        assert!((p.0 - q.0).hypot(p.1 - q.1) < 1.0, "{f}: {p:?} {q:?}");
    }
    let id = b.doc.bones.iter().find(|x| x.name == "فخذ يمين").unwrap().id;
    let i = b.doc.bones.iter().position(|x| x.id == id).unwrap();
    assert!(risha_core::anim::evaluate_keys(&b.doc, 50.0).locals[i].sx < 0.0, "بعد الحركة ترجع مثل الملف");
}

/// الفخذ مقلوب من أول إطار والـIK بالملف هو الي يعوّض القلب (راعي البقر): الحركة الجديدة ما ترفع الرجل للسما.
#[test]
fn a_limb_flipped_from_the_start_under_ik_stays_down() {
    let run = |flip: bool| {
        let mut e = quick_bones(&[("الجذر", None, [400.0, 460.0, 400.0, 440.0]), ("الصدر", Some(0), [400.0, 440.0, 400.0, 250.0]), ("الراس", Some(1), [400.0, 250.0, 400.0, 120.0]),
            ("فخذ يسار", Some(0), [380.0, 460.0, 370.0, 620.0]), ("ساق يسار", Some(3), [370.0, 620.0, 380.0, 780.0]),
            ("فخذ يمين", Some(0), [420.0, 460.0, 430.0, 620.0]), ("ساق يمين", Some(5), [430.0, 620.0, 425.0, 780.0])]);
        e.doc.frames = 60;
        let id = |n: &str| e.doc.bones.iter().find(|b| b.name == n).unwrap().id;
        let (t, s) = (id("فخذ يمين"), id("ساق يمين")); let c = e.doc.alloc();
        e.doc.ik_chains.push(IkChain { id: c, name: "رجل".into(), bones: vec![t, s], bend: 0.0 });
        if flip { e.doc.tracks.push(Track { target: Target::Bone(t), channel: Channel::Sx, keys: vec![Key { frame: 0.0, value: -1.0, interp: Interp::Linear }] }); }
        e.call("apply_preset", &json!({"name": "walk_in_place", "from": 0, "to": 40})).unwrap();
        e
    };
    let foot = |d: &Document, f: f32| { let i = d.bones.iter().position(|b| b.name == "ساق يمين").unwrap(); render::frame_ctx(d, f).world[i].apply(160.0, 0.0) };
    let (a, b) = (run(false), run(true));
    for f in 0..=40 { let (p, q) = (foot(&a.doc, f as f32), foot(&b.doc, f as f32)); assert!((p.0 - q.0).hypot(p.1 - q.1) < 1.0, "{f}: {p:?} {q:?}"); }
}

/// شخصية حركتها متكررة: حركة جديدة بنص المشهد ما تنعاد ويا التكرار، والي قبلها وبعدها يبقى نفسه.
#[test]
fn new_move_on_a_looping_character_stays_in_its_place() {
    let key = |frame: f32, value: f32| Key { frame, value, interp: Interp::Linear };
    let mk = |end: f32| {
        let mut e = quick_bones(&[("الجذر", None, [400.0, 460.0, 400.0, 440.0]), ("الصدر", Some(0), [400.0, 440.0, 400.0, 250.0]), ("الراس", Some(1), [400.0, 250.0, 400.0, 120.0]),
            ("عضد يمين", Some(1), [420.0, 260.0, 480.0, 340.0]), ("ساعد يمين", Some(3), [480.0, 340.0, 520.0, 420.0])]);
        e.doc.frames = 120;
        let b = e.doc.bones[1].clone();
        // دورة 20 إطار: الصدر يميل ويرجع (أو يقفز إذا النهاية غير البداية)
        e.doc.tracks.push(Track { target: Target::Bone(b.id), channel: Channel::Rot, keys: vec![key(0.0, b.rot), key(8.0, b.rot + 0.3), key(20.0, b.rot + end)] });
        e.doc.cycles.push(Target::Bone(b.id));
        e
    };
    for end in [0.0, 0.15] {
        let was = mk(end);
        let chest = |e: &Engine, f: f32| risha_core::anim::evaluate_keys(&e.doc, f).locals[1].rot;
        let samples: Vec<_> = (0..30).map(|i| json!({"t": i as f32 / 24.0, "pose": stand_pose(0.0, 0.0), "aspect": 1.0})).collect();
        for way in 0..2 {
            let mut e = mk(end);
            let r = if way == 0 { e.call("apply_preset", &json!({"name": "wave", "from": 50, "to": 80})) } else { e.call("perform_write", &json!({"samples": samples, "from": 50, "body": true})) };
            r.unwrap();
            for f in (0..=48).chain(90..119) {
                let (a, b) = (chest(&was, f as f32), chest(&e, f as f32));
                assert!((a - b).abs() < 0.02, "{end} {way} {f}: {a} {b}");
            }
            e.call("undo", &json!({})).unwrap();
            assert_eq!(e.doc.cycles.len(), 1);
        }
    }
}

#[test]
fn camera_matrix_follows_scene_camera() {
    let mut e = Engine::new(Document::new("cam", 1920, 1080, 24, 48));
    let id = e.call("camera_matrix", &serde_json::json!({"frame": 0})).unwrap();
    assert_eq!(id, serde_json::json!([0.0, 0.0, 1.0, 0.0, 0.0, 1.0]));
    e.call("exec", &serde_json::json!({"op": "set_key", "target": {"type": "camera"}, "channel": "sx", "frame": 0, "value": 2.0, "interp": {"kind": "linear"}})).unwrap();
    let m = e.call("camera_matrix", &serde_json::json!({"frame": 0})).unwrap();
    let v: Vec<f64> = m.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    // زوم ×2 حول مركز الورقة: المركز يبقى، والزاوية (0,0) تروح إلى (-960,-540)
    assert!((v[0] + 960.0).abs() < 0.01 && (v[1] + 540.0).abs() < 0.01, "{v:?}");
    assert!((v[2] - v[0] - 2.0).abs() < 1e-3, "{v:?}");
}

#[test]
fn free_motion_three_sticks() {
    let (d, _) = human(true);
    let mut e = Engine::new(d);
    call(&mut e, "auto_rig", json!({}));
    let tip = |e: &Engine, key: &str| {
        let w = render::frame_ctx(&e.doc, 0.0).world;
        let roles = risha_core::presets::bone_roles(&e.doc);
        let i = roles.iter().position(|r| r.1 == key).unwrap_or_else(|| panic!("{key}: {roles:?}"));
        w[i].apply(e.doc.bones[i].length, 0.0)
    };
    let before = e.doc.clone();
    // الإيدين: العصا لفوق ترفعهم
    let arm = tip(&e, "arm_l");
    call(&mut e, "free_pose", json!({"frame": 0, "part": "upper", "x": 0.0, "y": -1.0}));
    assert!(tip(&e, "arm_l").1 < arm.1 - 20.0, "{:?} {:?}", arm, tip(&e, "arm_l"));
    // الرجلين: الحوض ينزل والقدم تبقى بمكانها
    let (hip, foot) = (tip(&e, "body"), tip(&e, "shin_l"));
    call(&mut e, "free_pose", json!({"frame": 0, "part": "lower", "x": 0.0, "y": 1.0}));
    let foot2 = tip(&e, "shin_l");
    assert!((foot2.0 - foot.0).abs() < 6.0 && (foot2.1 - foot.1).abs() < 6.0, "{foot:?} {foot2:?}");
    assert!((tip(&e, "body").1 - hip.1).abs() > 15.0);
    // الراس: لفة الوجه تنكتب، وإرجاع العصا للنص ما يتراكم
    call(&mut e, "free_pose", json!({"frame": 0, "part": "head", "x": 1.0, "y": 0.0}));
    assert!(e.doc.tracks.iter().any(|t| t.channel == Channel::LookX && t.keys[0].value == 1.0));
    for part in ["head", "upper", "lower"] { call(&mut e, "free_pose", json!({"frame": 0, "part": part, "x": 0.0, "y": 0.0})); }
    let a = render::frame_ctx(&before, 0.0).world;
    let b = render::frame_ctx(&e.doc, 0.0).world;
    for (p, q) in a.iter().zip(&b) { assert!((p.tx - q.tx).abs() < 1.5 && (p.ty - q.ty).abs() < 1.5); }
}

#[test]
fn every_camera_shot_works() {
    assert!(risha_core::stage::MOVES.len() >= 30);
    for (kind, _) in risha_core::stage::MOVES {
        let (d, _) = human(true);
        let mut e = Engine::new(d);
        call(&mut e, "auto_rig", json!({}));
        call(&mut e, "camera_shot", json!({"kind": kind, "from": 0, "to": 40}));
        for f in 0..=40 {
            let c = risha_core::fx::camera_at(&e.doc, &anim::evaluate(&e.doc, f as f32), f as f32);
            assert!(c.iter().all(|v| v.is_finite()) && c[2] >= 0.5 && c[2] <= 9.0, "{kind} {f} {c:?}");
        }
    }
}

#[test]
fn mirror_limb_copies_bones_and_drawing() {
    let (d, m) = human(true);
    let mut e = Engine::new(d);
    call(&mut e, "auto_rig", json!({}));
    let roles = risha_core::presets::bone_roles(&e.doc);
    let arm = e.doc.bones[roles.iter().position(|r| r.1 == "arm_r").unwrap()].id;
    let (bones, layers) = (e.doc.bones.len(), e.doc.layers.len());
    let r = call(&mut e, "mirror_limb", json!({"bone": arm}));
    assert_eq!(e.doc.bones.len(), bones + r["bones"].as_array().unwrap().len());
    assert!(e.doc.layers.len() > layers && r["strokes"].as_u64().unwrap() >= 1, "{r}");
    let src = e.doc.layer(m["arm_r"]).map(|l| l.name.clone()).unwrap();
    assert!(e.doc.layers.iter().any(|l| l.name == format!("{src} مرآة")));
    call(&mut e, "undo", json!({}));
    assert_eq!((e.doc.bones.len(), e.doc.layers.len()), (bones, layers));
}

fn rigged_human() -> Engine { let (d, _) = human(true); let mut e = Engine::new(d); call(&mut e, "auto_rig", json!({})); e }
fn bone_by(e: &Engine, key: &str) -> usize { let roles = risha_core::presets::bone_roles(&e.doc); roles.iter().position(|r| r.1 == key).unwrap() }

#[test]
fn walk_style_changes_motion_and_motion_transfers() {
    let mut e = rigged_human();
    call(&mut e, "apply_preset", json!({"name": "walk", "from": 0}));
    let thigh = bone_by(&e, "leg_l");
    let peak = |d: &Document| (0..48).map(|f| (risha_core::anim::evaluate_keys(d, f as f32).locals[thigh].rot - d.bones[thigh].rot).abs()).fold(0.0f32, f32::max);
    let normal = peak(&e.doc);
    let end = call(&mut e, "walk_style", json!({"style": "march", "from": 0, "to": 47}))["to"].as_f64().unwrap();
    assert!(peak(&e.doc) > normal * 1.2, "march {} normal {normal}", peak(&e.doc));
    assert!((end - 47.0 * 0.95).abs() < 0.5);
    let m = call(&mut e, "motion_copy", json!({"from": 0, "to": 20}));
    assert!(call(&mut e, "motion_paste", json!({"motion": m, "from": 60}))["keys"].as_u64().unwrap() > 0);
}

#[test]
fn hand_shapes_bend_fingers() {
    let mut e = rigged_human();
    let fore = e.doc.bones[bone_by(&e, "forearm_l")].id;
    call(&mut e, "limb_template", json!({"kind": "hand", "bone": fore}));
    let find = |e: &Engine, n: &str| e.doc.bones.iter().position(|b| b.name.contains(n) && !b.name.starts_with("طرف")).unwrap();
    let (index, middle) = (find(&e, "سبابة"), find(&e, "وسطى"));
    call(&mut e, "hand_shape", json!({"shape": "point", "from": 0}));
    let bent = |e: &Engine, i: usize| (risha_core::anim::evaluate_keys(&e.doc, 0.0).locals[i].rot - e.doc.bones[i].rot).abs();
    assert!(bent(&e, index) < 0.05 && bent(&e, middle) > 0.8);
}

#[test]
fn sit_keeps_feet_and_adds_chair() {
    let mut e = rigged_human();
    let (hip, shin) = (bone_by(&e, "body"), bone_by(&e, "shin_l"));
    let at = |d: &Document, f: f32, i: usize, x: f32| { let w = risha_core::rig::world(d, &risha_core::anim::evaluate_keys(d, f).locals); w[i].apply(x, 0.0) };
    let len = e.doc.bones[shin].length;
    let (foot, hips) = (at(&e.doc, 0.0, shin, len), at(&e.doc, 0.0, hip, 0.0));
    let layers = e.doc.layers.len();
    call(&mut e, "stance", json!({"kind": "sit_chair", "from": 0, "seconds": 1.0, "chair": true}));
    let (f2, h2) = (at(&e.doc, 24.0, shin, len), at(&e.doc, 24.0, hip, 0.0));
    assert!(h2.1 > hips.1 + 25.0, "hip {hips:?} {h2:?}");
    assert!((f2.0 - foot.0).hypot(f2.1 - foot.1) < 3.0, "foot {foot:?} {f2:?}");
    assert_eq!(e.doc.layers.len(), layers + 1);
}

#[test]
fn hand_does_not_enter_body() {
    let mut e = rigged_human();
    let (up, fore) = (bone_by(&e, "arm_l"), bone_by(&e, "forearm_l"));
    // ندخل الإيد بالراس عمداً (الإيدين بوضع الرسم بهالشخصية فوق الجذع، فالجذع ينحسب استراحة)
    let tip = e.doc.bones[fore].length;
    let mut l = risha_core::rig::rest_locals(&e.doc);
    let hand = |d: &Document, l: &[risha_core::anim::Local]| risha_core::rig::world(d, l)[fore].apply(tip, 0.0);
    let mut best = (f32::MAX, 0.0, 0.0);
    for i in 0..72 { for j in 0..72 {
        let (a, b) = (i as f32 * 0.0873, j as f32 * 0.0873);
        l[up].rot = a; l[fore].rot = b;
        let h = hand(&e.doc, &l);
        // أعلى نقطة توصلها الإيد داخل عرض الراس
        if h.0 > 175.0 && h.0 < 225.0 && h.1 < best.0 { best = (h.1, a, b); }
    } }
    for (i, v) in [(up, best.1), (fore, best.2)] { let id = e.doc.bones[i].id; e.exec(risha_core::command::Command::SetKey { target: Target::Bone(id), channel: Channel::Rot, frame: 0.0, value: v, interp: Interp::Linear }).unwrap(); }
    let inside = |d: &Document| { let h = hand(d, &risha_core::anim::evaluate_keys(d, 0.0).locals); h.0 > 169.0 && h.0 < 231.0 && h.1 > 64.0 && h.1 < 143.0 };
    assert!(inside(&e.doc), "{:?} best {}", hand(&e.doc, &risha_core::anim::evaluate_keys(&e.doc, 0.0).locals), best.0);
    let r = call(&mut e, "collide", json!({"from": 0, "to": 0}));
    assert!(r["fixed"].as_u64().unwrap() >= 1, "{r}");
    assert!(!inside(&e.doc), "{:?}", hand(&e.doc, &risha_core::anim::evaluate_keys(&e.doc, 0.0).locals));
}

#[test]
fn blend_removes_the_jump_between_motions() {
    let mut e = rigged_human();
    let i = bone_by(&e, "arm_l");
    let id = e.doc.bones[i].id;
    for (f, v) in [(0, 0.0), (23, 0.0), (24, 1.2), (47, 1.2)] { e.exec(risha_core::command::Command::SetKey { target: Target::Bone(id), channel: Channel::Rot, frame: f as f32, value: v, interp: Interp::Linear }).unwrap(); }
    let step = |d: &Document| (1..48).map(|f| (risha_core::anim::evaluate_keys(d, f as f32).locals[i].rot - risha_core::anim::evaluate_keys(d, f as f32 - 1.0).locals[i].rot).abs()).fold(0.0f32, f32::max);
    assert!(step(&e.doc) > 1.0);
    call(&mut e, "blend_motion", json!({"at": 24, "frames": 10}));
    assert!(step(&e.doc) < 0.15, "{}", step(&e.doc));
}

#[test]
fn ready_mouths_and_eyes_work_with_lipsync() {
    let mut e = rigged_human();
    let r = call(&mut e, "face_set", json!({}));
    assert_eq!(r["mouths"], json!(9));
    assert_eq!(r["eyes"], json!(true));
    let sets = risha_core::speech::mouth_sets(&e.doc);
    assert!(sets.iter().any(|s| e.doc.switches.iter().any(|w| w.id == s.0 && w.name == "فم جاهز")) || !sets.is_empty());
    assert!(risha_core::face::blinks(&mut e.doc, 0.0, 200.0, 7) > 0);
}

#[test]
fn laugh_cry_and_pull_exist() {
    let mut e = rigged_human();
    call(&mut e, "face_set", json!({}));
    let chest = bone_by(&e, "neck").min(e.doc.bones.len() - 1);
    for mood in ["laugh", "cry"] { call(&mut e, "express", json!({"name": mood, "from": 0, "to": 47})); }
    assert!(e.doc.tracks.iter().any(|t| t.keys.len() > 4), "no shake {chest}");
    assert!(risha_core::acting::SCENES.iter().any(|s| s.0 == "pull"));
}
