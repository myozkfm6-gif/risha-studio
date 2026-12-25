//! الاستدارة، رفع الإيد من الكاميرا، والإيد لحالها بدون وجه.
use risha_core::{model::*, render, Engine};
use serde_json::{json, Value};

fn rect(id: Id, x0: f32, y0: f32, x1: f32, y1: f32, c: u32) -> Stroke {
    let points: Vec<Pt> = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect();
    serde_json::from_value(json!({"id": id, "color": c, "width": 2.0, "brush": "marker", "opacity": 1.0, "points": points, "fill": c, "closed": true})).unwrap()
}
/// إنسان مباوع يمين: عيونه وخشمه بنص الوجه الأيمن.
fn person() -> Engine {
    let mut d = Document::new("p", 800, 800, 24, 72); d.layers.clear();
    let mut add = |n: &str, r: [f32; 4], c: u32| { let (l, s) = (d.alloc(), d.alloc()); let mut y = Layer::new_draw(l, n); y.cells[0].strokes.push(rect(s, r[0], r[1], r[2], r[3], c)); d.layers.push(y); };
    for (n, r, c) in [("RightArm", [320., 260., 350., 420.], 0xFF804020u32), ("RightLeg", [360., 420., 390., 620.], 0xFF203080), ("Body", [350., 250., 450., 430.], 0xFF30A050), ("LeftLeg", [410., 420., 440., 620.], 0xFF203080), ("LeftArm", [450., 260., 480., 420.], 0xFF804020), ("Head", [340., 100., 460., 240.], 0xFFFFCC99), ("Nose", [455., 165., 490., 185.], 0xFFEE8866)] { add(n, r, c); }
    let mut e = Engine::new(d);
    e.call("auto_build_skeleton", &json!({})).unwrap();
    e
}
fn layer(e: &Engine, n: &str, f: f32) -> [f32; 4] {
    let ctx = render::frame_ctx(&e.doc, f); let li = e.doc.layers.iter().position(|l| l.name == n).unwrap();
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for s in render::layer_shapes(&e.doc, &ctx, li, f as u32, None) { for p in s { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; } } b
}
fn mid(b: [f32; 4]) -> (f32, f32) { ((b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5) }
/// نقاط واحد گاعد گدام الموبايل. `arm` (كوع، رسغ) لليمين، و`vis` شگد النموذج واثق.
fn pose(arm: Option<[(f32, f32); 2]>, vis: f32) -> Value {
    let mut p = vec![[0.5f32, 0.3, 0.0]; 33];
    for (i, x, y, v) in [(0, 0.5, 0.35, 1.0), (7, 0.44, 0.35, 1.0), (8, 0.56, 0.35, 1.0), (11, 0.35, 0.65, 1.0), (12, 0.65, 0.65, 1.0), (13, 0.3, 1.3, 0.1), (14, 0.7, 1.3, 0.1), (15, 0.3, 1.7, 0.02), (16, 0.7, 1.7, 0.02)] { p[i] = [1.0 - x, y, v]; }
    if let Some([e, w]) = arm { p[14] = [1.0 - e.0, e.1, vis]; p[16] = [1.0 - w.0, w.1, vis]; }
    json!(p)
}
fn head(yaw: f32) -> Value { let (s, c) = yaw.sin_cos(); json!([c, 0, s, 0, 0, 1, 0, 0, -s, 0, c, 0, 0, 0, -60, 1]) }
fn play(e: &mut Engine, f: impl Fn(f32) -> Value) { for i in 0..45 { let t = i as f32 / 30.0; let mut v = f(t); v["t"] = json!(t); e.call("perform_frame", &v).unwrap(); } }

#[test]
fn raised_arm_is_followed_even_when_the_camera_is_unsure() {
    for vis in [0.95, 0.3] {
        let mut e = person();
        e.call("perform_start", &json!({"body": true})).unwrap();
        play(&mut e, |_| json!({"shapes": {"jawOpen": 0.02}, "head": head(0.0), "pose": pose(None, 0.0), "aspect": 1.0}));
        let rest = layer(&e, "LeftArm", 0.0);
        assert!(rest[3] > 400.0, "الإيد نازلة ومو مبيّنة: تبقى بمكانها {rest:?}");
        play(&mut e, |_| json!({"shapes": {"jawOpen": 0.02}, "head": head(0.0), "pose": pose(Some([(0.85, 0.5), (0.85, 0.2)]), vis), "aspect": 1.0}));
        let up = layer(&e, "LeftArm", 0.0);
        assert!(up[1] < 190.0 && up[3] < 330.0, "ثقة {vis}: الإيد لازم تنرفع {up:?}");
    }
}

#[test]
fn turning_your_head_turns_a_side_view_character_and_back() {
    let mut e = person();
    let before = serde_json::to_string(&e.doc).unwrap();
    e.call("perform_start", &json!({"body": true})).unwrap();
    let say = |y: f32| move |_: f32| json!({"shapes": {"jawOpen": 0.02}, "head": head(y), "pose": pose(None, 0.0), "aspect": 1.0});
    play(&mut e, say(0.0)); let (h, n) = (mid(layer(&e, "Head", 0.0)), mid(layer(&e, "Nose", 0.0))); assert!(n.0 > h.0 + 40.0);
    play(&mut e, say(-0.6)); let (h, n) = (mid(layer(&e, "Head", 0.0)), mid(layer(&e, "Nose", 0.0)));
    assert!(n.0 < h.0 - 40.0, "صديت يسار: الشخصية تصد يسار {h:?} {n:?}");
    let (hd, lg) = (layer(&e, "Head", 0.0), layer(&e, "LeftLeg", 0.0)); assert!(hd[3] < lg[1], "وما تنقلب على راسها");
    play(&mut e, say(0.0)); assert!(mid(layer(&e, "Nose", 0.0)).0 > mid(layer(&e, "Head", 0.0)).0 + 40.0, "ترجع لوجهها");
    e.call("perform_stop", &json!({})).unwrap();
    assert_eq!(before, serde_json::to_string(&e.doc).unwrap(), "المعاينة ما تغير المشروع");
    // التسجيل يحفظ الاستدارة، وينفتح مثل ما هو، ويرجع بتراجع واحد
    let s: Vec<Value> = (0..60).map(|i| { let mut v = say(if i < 20 { 0.0 } else { -0.6 })(0.0); v["t"] = json!(i as f32 / 30.0); v }).collect();
    let mut n0 = say(0.0)(0.0); n0["t"] = json!(0.0);
    e.call("perform_write", &json!({"samples": s, "from": 0, "body": true, "neutral": n0})).unwrap();
    let nose = |e: &Engine, f: f32| mid(layer(e, "Nose", f)).0 - mid(layer(e, "Head", f)).0;
    assert!(nose(&e, 5.0) > 40.0 && nose(&e, 38.0) < -40.0, "{} {}", nose(&e, 5.0), nose(&e, 38.0));
    let d: Document = serde_json::from_str(&serde_json::to_string(&e.doc).unwrap()).unwrap();
    assert!(nose(&Engine::new(d), 38.0) < -40.0);
    e.call("undo", &json!({})).unwrap(); assert_eq!(before, serde_json::to_string(&e.doc).unwrap());
}

#[test]
fn a_hand_alone_moves_the_arm() {
    let mut e = person();
    let rest = layer(&e, "LeftArm", 0.0);
    e.call("perform_start", &json!({"body": true})).unwrap();
    // إيد يمين المراية: الرسغ جوه والأصابع لفوگ ولبرا
    let hand = |x: f32, y: f32| { let mut h = vec![[0.0f32; 3]; 21]; h[0] = [1.0 - x, y, 0.0]; for f in 0..5 { for j in 1..5 { let k = j as f32 * 0.05; h[f * 4 + j] = [1.0 - (x + 0.02 + 0.03 * f as f32 + k * 0.3), y - 0.05 - k, 0.0]; } } json!({"hands": [h], "aspect": 0.6}) };
    play(&mut e, |_| hand(0.6, 0.6));
    let a = layer(&e, "LeftArm", 0.0); assert!(a[1] < rest[1] - 30.0, "الذراع ترتفع: {rest:?} ← {a:?}");
    play(&mut e, |_| hand(0.6, 0.35));
    let b = layer(&e, "LeftArm", 0.0); assert!(b[1] < a[1] - 15.0, "ترفع إيدك أعلى: ترتفع أعلى {a:?} ← {b:?}");
}

#[test]
fn walking_the_other_way_mirrors_and_travels_and_can_come_back() {
    let mut e = person();
    let side = |e: &Engine, f: f32| (mid(layer(e, "Nose", f)).0 - mid(layer(e, "Head", f)).0).signum();
    let body = |e: &Engine, f: f32| mid(layer(e, "Body", f)).0;
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 30, "direction": -1, "distance": 200})).unwrap();
    assert_eq!(side(&e, 10.0), -1.0); assert!(body(&e, 0.0) - body(&e, 29.0) > 120.0, "{} {}", body(&e, 0.0), body(&e, 29.0));
    assert!(layer(&e, "Head", 15.0)[3] < layer(&e, "LeftLeg", 15.0)[3], "واگف على رجليه");
    let end = body(&e, 30.0);
    e.call("apply_preset", &json!({"name": "walk", "from": 31, "to": 60, "direction": 1, "distance": 200})).unwrap();
    assert_eq!((side(&e, 10.0), side(&e, 45.0)), (-1.0, 1.0)); assert!((body(&e, 31.0) - end).abs() < 25.0 && body(&e, 59.0) - end > 120.0, "{end} {} {}", body(&e, 31.0), body(&e, 59.0));
}

#[test]
fn dragging_a_bone_of_a_turned_character_goes_to_the_finger() {
    let mut e = person();
    e.call("apply_preset", &json!({"name": "idle", "from": 0, "to": 40, "turn": true})).unwrap();
    let i = e.doc.bones.iter().position(|b| b.name.to_lowercase().contains("arm")).unwrap(); let id = e.doc.bones[i].id;
    let w = render::frame_ctx(&e.doc, 10.0).world[i]; let o = (w.tx, w.ty); let to = (o.0 - 80.0, o.1 - 60.0);
    e.call("pose", &json!({"frame": 10, "bone": id, "x": to.0, "y": to.1, "mode": "rotate"})).unwrap();
    let w = render::frame_ctx(&e.doc, 10.0).world[i]; let z = w.apply(e.doc.bones[i].length, 0.0);
    let (a, b) = ((z.1 - w.ty).atan2(z.0 - w.tx), (to.1 - w.ty).atan2(to.0 - w.tx));
    assert!((a - b).sin().abs() < 0.05 && (a - b).cos() > 0.9, "{a} {b}");
}
