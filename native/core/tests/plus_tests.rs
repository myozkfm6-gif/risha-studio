use risha_core::{anim, model::*, plus, render, Engine};
use serde_json::{json, Value};

fn eng() -> Engine { Engine::new(Document::new("t", 400, 400, 24, 48)) }
fn sq(e: &mut Engine, layer: Id, x: f32, y: f32, w: f32, h: f32, fill: u32, line: f32) -> Id {
    // محيط بنقاط كثيرة حتى التشويه يبين
    let mut p = vec![]; let n = 12;
    for i in 0..n { let t = i as f32 / n as f32; p.push((x + w * t, y)); } for i in 0..n { let t = i as f32 / n as f32; p.push((x + w, y + h * t)); }
    for i in 0..n { let t = i as f32 / n as f32; p.push((x + w - w * t, y + h)); } for i in 0..n { let t = i as f32 / n as f32; p.push((x, y + h - h * t)); }
    let r = e.call("exec", &json!({"op":"add_strokes","layer":layer,"frame":0,"strokes":[{"id":0,"color":0xFF000000u32,"width":line,"brush":"ink","opacity":1.0,"fill":fill,"closed":true,"points":p.iter().map(|p| json!({"x":p.0,"y":p.1,"p":1.0})).collect::<Vec<_>>()}]})).unwrap();
    let _ = r; e.doc.layer(layer).unwrap().cells[0].strokes.last().unwrap().id
}
fn new_layer(e: &mut Engine, n: &str) -> Id { e.call("exec", &json!({"op":"add_layer","name":n})).unwrap(); e.doc.layers.last().unwrap().id }
fn polys(v: &[f32]) -> Vec<(u32, f32, Vec<(f32, f32)>)> {
    let mut out = vec![]; let mut i = 1;
    while i < v.len() { let k = v[i]; i += if k == 2.0 { 4 } else if k == 0.0 { let n = v[i + 7] as usize; out.push((((v[i + 3] as u32) << 16) | v[i + 4] as u32, v[i + 5], (0..n).map(|j| (v[i + 8 + j * 2], v[i + 9 + j * 2])).collect())); 8 + n * 2 }
        else if k == 5.0 { 8 } else if k == 9.0 { 7 } else if k == 3.0 { let mut j = i + 4; for _ in 0..v[i + 3] as usize { j += 1 + v[j] as usize * 2; } j - i } else if k == 6.0 { 11 + ((v[i + 9] + 1.0) * (v[i + 10] + 1.0)) as usize * 2 } else { panic!("{k}") }; }
    out
}
fn list(e: &Engine, f: f32) -> Vec<(u32, f32, Vec<(f32, f32)>)> { polys(&render::draw_list(&e.doc, f, None)) }
fn bb(p: &[(f32, f32)]) -> [f32; 4] { p.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, q| [b[0].min(q.0), b[1].min(q.1), b[2].max(q.0), b[3].max(q.1)]) }
fn undo_is_clean(e: &mut Engine, before: &Value) { e.call("undo", &json!({})).unwrap(); let mut now = serde_json::to_value(&e.doc).unwrap(); now["next_id"] = before["next_id"].clone(); assert_eq!(&now, before); e.call("redo", &json!({})).unwrap(); }

#[test]
fn global_style_recolours_every_user_and_removal_keeps_look() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 10.0, 10.0, 50.0, 50.0, 0xFFFF0000, 3.0); sq(&mut e, l, 90.0, 10.0, 50.0, 50.0, 0xFFFF0000, 3.0);
    let id = e.call("style_set", &json!({"name":"جلد","fill":0xFF00FF00u32})).unwrap();
    e.call("style_apply", &json!({"layer":l,"style":id})).unwrap();
    let green = |e: &Engine, c: u32| list(e, 0.0).iter().filter(|p| p.0 == c).count();
    assert_eq!(green(&e, 0xFF00FF00), 2);
    let before = serde_json::to_value(&e.doc).unwrap();
    e.call("style_set", &json!({"id":id,"fill":0xFF0000FFu32})).unwrap(); assert_eq!(green(&e, 0xFF0000FF), 2);
    undo_is_clean(&mut e, &before);
    e.call("style_remove", &json!({"id":id})).unwrap(); assert_eq!(green(&e, 0xFF0000FF), 2); assert!(e.doc.plus.is_none());
}

#[test]
fn stroke_draws_itself_and_width_animates() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 50.0, 50.0, 200.0, 200.0, 0xFFFF0000, 4.0);
    e.call("draw_on", &json!({"layer":l,"from":0,"len":20})).unwrap();
    assert!(list(&e, 0.0).is_empty());
    let mid = list(&e, 10.0); assert_eq!(mid.len(), 1); // نص الخط، بلا تعبئة
    let b = bb(&mid[0].2); assert!(b[2] > 245.0 && b[3] > 245.0 && b[0] >= 46.0, "{b:?}");
    assert!(!mid[0].2.iter().any(|p| p.0 < 60.0 && p.1 > 150.0));
    assert_eq!(list(&e, 25.0).len(), 2);
    e.call("draw_on", &json!({"layer":l,"from":0,"len":0})).unwrap();
    e.call("width_key", &json!({"layer":l,"frame":20,"k":4.0})).unwrap();
    let w = |f: f32| 50.0 - bb(&list(&e, f)[1].2)[0]; assert!((w(0.0) - 2.0).abs() < 0.5 && w(20.0) > w(0.0) * 3.0 && w(10.0) > w(0.0) * 1.8, "{} {} {}", w(0.0), w(10.0), w(20.0));
}

#[test]
fn colour_points_halftone_and_shade() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 50.0, 50.0, 200.0, 200.0, 0xFFFF0000, 0.0);
    e.call("color_dot", &json!({"layer":l,"frame":0,"x":100,"y":100,"r":40,"color":0xFFFFFF00u32})).unwrap();
    assert!(e.call("color_dot", &json!({"layer":l,"frame":0,"x":5,"y":5,"r":40,"color":0xFFFFFF00u32})).is_err());
    assert_eq!(list(&e, 0.0).len(), 2);
    e.call("halftone", &json!({"layer":l,"value":{"color":0xFF000000u32,"size":14,"from":0.2,"to":1.0}})).unwrap();
    let v = list(&e, 0.0); assert!(v.len() > 200 && v.len() < 1600, "{}", v.len());
    for p in &v { let b = bb(&p.2); assert!(b[0] >= 49.9 && b[1] >= 49.9 && b[2] <= 250.1 && b[3] <= 250.1, "نقطة طالعة {b:?}"); }
    assert_eq!(e.call("auto_shade", &json!({"layer":l,"strength":0.5})).unwrap(), json!(1)); assert!(e.doc.layers[0].cells[0].strokes[0].shade.is_some());
    e.call("auto_shade", &json!({"layer":l,"strength":0.0})).unwrap(); assert!(e.doc.layers[0].cells[0].strokes[0].shade.is_none());
}

#[test]
fn curver_bends_without_bones_and_keeps_thickness() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 50.0, 190.0, 300.0, 20.0, 0xFFFF0000, 0.0);
    let flat = list(&e, 0.0)[0].2.clone();
    e.call("curver_add", &json!({"layer":l,"n":4})).unwrap();
    let r = e.call("shape_points", &json!({"layer":l,"frame":0})).unwrap(); let mut p: Vec<[f32; 2]> = serde_json::from_value(r["curver"].clone()).unwrap();
    p[2] = [240.0, 140.0]; p[3] = [300.0, 90.0];
    e.call("shape_key", &json!({"layer":l,"what":"curver","at":20,"pts":p})).unwrap();
    assert_eq!(list(&e, 0.0)[0].2, flat);
    let b = &list(&e, 20.0)[0].2; assert!(bb(b)[1] < 100.0);
    // كل نقطة فوگ ونظيرتها جوه يبقون بنفس السُمك
    for i in 2..11 { let (a, c) = (b[i], b[36 - i]); let d = (a.0 - c.0).hypot(a.1 - c.1); assert!((d - 20.0).abs() < 4.0, "سُمك {d} يم {i}"); }
}

#[test]
fn turn_like_a_ball_keeps_outline_and_moves_features() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 200.0, 200.0, 0xFFFF0000, 0.0); let n = new_layer(&mut e, "خشم"); sq(&mut e, n, 190.0, 190.0, 20.0, 20.0, 0xFF00FF00, 0.0);
    let c = e.call("turn_add", &json!({"layers":[l, n],"max":40})).unwrap(); let c = c.as_u64().unwrap();
    let still = list(&e, 0.0);
    e.call("exec", &json!({"op":"set_key","target":{"type":"controller","id":c},"channel":"x","frame":0,"value":1.0})).unwrap();
    let t = list(&e, 0.0); let (a, b) = (bb(&still[1].2), bb(&t[1].2)); assert!(b[0] > a[0] + 40.0 && b[2] < 300.0, "{a:?} {b:?}");
    let (a, b) = (bb(&still[0].2), bb(&t[0].2)); assert!((a[0] - b[0]).abs() < 1.0 && (a[2] - b[2]).abs() < 1.0);
}

#[test]
fn warp_pulls_drawn_points_exactly() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 200.0, 200.0, 0xFFFF0000, 0.0);
    let n = e.call("warp_add", &json!({"layer":l,"loops":[[[100,100],[300,100]],[[100,300],[300,300]]]})).unwrap().as_u64().unwrap() as usize; assert_eq!(n, 24);
    let r = e.call("shape_points", &json!({"layer":l,"frame":0})).unwrap(); let mut p: Vec<[f32; 2]> = serde_json::from_value(r["warp"].clone()).unwrap();
    for q in &mut p[12..] { q[1] += 30.0; }
    e.call("shape_key", &json!({"layer":l,"what":"warp","at":0,"pts":p})).unwrap();
    let b = bb(&list(&e, 0.0)[0].2); assert!((b[1] - 100.0).abs() < 2.0 && (b[3] - 330.0).abs() < 2.0, "{b:?}");
}

#[test]
fn liquid_joins_near_shapes_only() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 50.0, 50.0, 60.0, 60.0, 0xFFFF0000, 0.0); let b = sq(&mut e, l, 118.0, 50.0, 60.0, 60.0, 0xFFFF0000, 0.0);
    assert_eq!(list(&e, 0.0).len(), 2);
    e.call("liquid_set", &json!({"layer":l,"gap":24})).unwrap(); let v = list(&e, 0.0); assert_eq!(v.len(), 1);
    let q = bb(&v[0].2); assert!((q[0] - 50.0).abs() < 1.5 && (q[2] - 178.0).abs() < 1.5 && (q[1] - 50.0).abs() < 1.5, "الحجم تغير {q:?}");
    e.call("exec", &json!({"op":"transform_strokes","layer":l,"ids":[b],"m":[1,0,0,1,120,0]})).unwrap(); assert_eq!(list(&e, 0.0).len(), 2);
}

#[test]
fn orbit_passes_behind_then_front() {
    let mut e = eng(); let sun = e.doc.layers[0].id; sq(&mut e, sun, 150.0, 150.0, 100.0, 100.0, 0xFFFF0000, 0.0); let m = new_layer(&mut e, "قمر"); sq(&mut e, m, 10.0, 10.0, 20.0, 20.0, 0xFF0000FF, 0.0);
    e.call("orbit", &json!({"layer":m,"around":sun,"rx":100,"ry":20,"frames":40})).unwrap();
    assert_eq!(list(&e, 10.0).last().unwrap().0, 0xFF0000FF); assert_eq!(list(&e, 30.0)[0].0, 0xFF0000FF);
}

#[test]
fn patch_covers_joint_with_target_fill() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 100.0, 40.0, 0xFFFF0000, 3.0);
    let r = e.call("add_bone_world", &json!({"x0":100,"y0":120,"x1":200,"y1":120})).unwrap(); let b = r.as_u64().or(r["id"].as_u64()).unwrap();
    let p = e.call("patch_make", &json!({"bone":b,"target":l,"r":15})).unwrap().as_u64().unwrap();
    let v = list(&e, 0.0); assert_eq!(v.len(), 3); assert_eq!(v[2].0, 0xFFFF0000); assert_eq!(e.doc.layers.last().unwrap().id, p);
}

#[test]
fn vitruvian_bones_show_one_set() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 10.0, 10.0, 30.0, 30.0, 0xFFFF0000, 0.0); let m = new_layer(&mut e, "جانب"); sq(&mut e, m, 100.0, 10.0, 30.0, 30.0, 0xFF0000FF, 0.0);
    let mut bone = |x: f32| { let r = e.call("add_bone_world", &json!({"x0":x,"y0":10,"x1":x + 40.0,"y1":10,"root":true})).unwrap(); r.as_u64().or(r["id"].as_u64()).unwrap() };
    let (a, b) = (bone(10.0), bone(100.0));
    for i in 0..2 { e.doc.bones[i].parent = None; }
    e.doc.layer_mut(l).unwrap().bone = Some(a); e.doc.layer_mut(m).unwrap().bone = Some(b);
    let id = e.call("bone_set_add", &json!({"name":"إيد","options":[{"name":"أمام","bones":[a]},{"name":"جانب","bones":[b]}]})).unwrap();
    e.call("bone_set_key", &json!({"id":id,"frame":10,"option":1})).unwrap();
    assert_eq!(list(&e, 0.0).iter().map(|p| p.0).collect::<Vec<_>>(), [0xFFFF0000]); assert_eq!(list(&e, 12.0).iter().map(|p| p.0).collect::<Vec<_>>(), [0xFF0000FF]);
    assert_eq!(e.call("off_bones", &json!({"frame":12})).unwrap(), json!([a]));
}

#[test]
fn obj_model_draws_near_faces() {
    let mut e = eng();
    let cube = "v -1 -1 -1\nv 1 -1 -1\nv 1 1 -1\nv -1 1 -1\nv -1 -1 1\nv 1 -1 1\nv 1 1 1\nv -1 1 1\nf 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 4 8 7 3\nf 2 3 7 6\nf 1 5 8 4\n";
    let r = e.call("import_obj", &json!({"obj":cube,"name":"مكعب"})).unwrap(); assert_eq!(r["faces"], json!(6));
    let v = list(&e, 0.0); assert_eq!(v.len(), 6, "ثلاث أوجه ظاهرة وحوافها"); let b = bb(&v.iter().flat_map(|p| p.2.clone()).collect::<Vec<_>>()); assert!(b[0] > 0.0 && b[2] < 400.0 && b[2] - b[0] > 150.0);
    assert!(e.call("import_obj", &json!({"obj":"v 0 0 0"})).is_err());
}

#[test]
fn can_pyramid_stands_then_ball_knocks_it() {
    let mut e = eng(); let mut cans = vec![]; let base = e.doc.layers[0].id; sq(&mut e, base, 200.0, 370.0, 24.0, 30.0, 0xFFFF0000, 0.0); cans.push(base);
    for (x, y) in [(226.0, 370.0), (252.0, 370.0), (213.0, 340.0), (239.0, 340.0), (226.0, 310.0)] { let l = new_layer(&mut e, "علبة"); sq(&mut e, l, x, y, 24.0, 30.0, 0xFFFF0000, 0.0); cans.push(l); }
    let b: Vec<Value> = cans.iter().map(|l| json!({"layer": l})).collect();
    e.call("bodies_run", &json!({"bodies":b,"to":48})).unwrap();
    // الهرم واگف لوحده ثانيتين: ما يتحرك أكثر من بكسل ونص
    let p = anim::evaluate(&e.doc, 47.0); for m in &p.layer_move { assert!(m[0].abs() < 1.5 && m[1].abs() < 1.5 && m[2].abs() < 0.05, "الهرم ما ثبت {m:?}"); }
    let ball = new_layer(&mut e, "كرة"); let id = sq(&mut e, ball, 20.0, 340.0, 40.0, 40.0, 0xFF0000FF, 0.0);
    for p in &mut e.doc.layer_mut(ball).unwrap().cells[0].strokes.iter_mut().find(|s| s.id == id).unwrap().points { let (x, y) = (p.x - 40.0, p.y - 360.0); let k = 20.0 / x.hypot(y); p.x = 40.0 + x * k; p.y = 360.0 + y * k; }
    let mut b = b; b.push(json!({"layer":ball,"round":true,"mass":3.0,"vx":900.0,"vy":-120.0}));
    e.call("bodies_run", &json!({"bodies":b,"to":72,"walls":true})).unwrap();
    let p = anim::evaluate(&e.doc, 72.0); assert!(p.layer_move[..6].iter().filter(|m| m[0].hypot(m[1]) > 15.0).count() >= 4, "{:?}", p.layer_move);
    // محد ينزل جوه الأرض أو يطلع من الجدار أو يدخل بالثاني
    for f in [20.0, 40.0, 72.0] { let v = list(&e, f); for q in &v { let b = bb(&q.2); assert!(b[3] < 403.5 && b[0] > -3.5 && b[2] < 403.5, "إطار {f}: {b:?}"); } }
    let before = serde_json::to_value(&e.doc).unwrap(); let again = b.clone(); e.call("bodies_run", &json!({"bodies":again,"to":72,"walls":true})).unwrap();
    assert_eq!(serde_json::to_value(&e.doc).unwrap()["tracks"], before["tracks"], "نفس الإعداد لازم يعطي نفس النتيجة");
}

#[test]
fn features_survive_joining_another_project() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 100.0, 100.0, 0xFFFF0000, 0.0);
    let id = e.call("style_set", &json!({"fill":0xFF00FF00u32})).unwrap(); e.call("style_apply", &json!({"layer":l,"style":id})).unwrap(); e.call("curver_add", &json!({"layer":l})).unwrap();
    let j = serde_json::to_string(&e.doc).unwrap(); let d: Document = serde_json::from_str(&j).unwrap(); assert_eq!(d, e.doc);
    let mut p: plus::LayerPlus = (**d.layers[0].plus.as_ref().unwrap()).clone(); p.moved(&|i| i + 1000, &|x, y| (x * 2.0 + 10.0, y * 2.0));
    assert_eq!(p.curver.unwrap().rest[0][1], 300.0);
}

#[test]
fn touches_follow_a_moved_layer_and_clear_works() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 100.0, 100.0, 0xFFFF0000, 0.0);
    let r = e.call("add_bone_world", &json!({"x0":100,"y0":150,"x1":200,"y1":150})).unwrap(); let b = r.as_u64().or(r["id"].as_u64()).unwrap();
    e.doc.layer_mut(l).unwrap().bone = Some(b);
    e.call("pose", &json!({"frame":5,"bone":b,"x":150,"y":220,"mode":"move"})).unwrap();
    let now = bb(&list(&e, 5.0)[0].2);
    // المستخدم يحوّط المربع بمكانه الجديد: المنحني يطلع بنفس المكان الي لمسه
    let mid = [(now[0] + now[2]) / 2.0, (now[1] + now[3]) / 2.0];
    let ring: Vec<[f32; 2]> = (0..=20).map(|i| { let a = i as f32 / 20.0 * 6.283; [mid[0] + a.cos() * 20.0, mid[1] + a.sin() * 20.0] }).collect();
    e.call("warp_add", &json!({"layer":l,"frame":5,"loops":[ring]})).unwrap();
    let p = e.call("shape_points", &json!({"layer":l,"frame":5})).unwrap(); let w: Vec<[f32; 2]> = serde_json::from_value(p["warp"].clone()).unwrap();
    for q in &w { let d = (q[0] - mid[0]).hypot(q[1] - mid[1]); assert!((d - 20.0).abs() < 1.5, "{d}"); }
    let mv: Vec<[f32; 2]> = w.iter().map(|q| [q[0] + 12.0, q[1]]).collect();
    e.call("shape_key", &json!({"layer":l,"what":"warp","at":5,"frame":5,"pts":mv})).unwrap();
    let c = bb(&list(&e, 5.0)[0].2); assert!((c[0] - now[0] - 12.0).abs() < 3.0, "{c:?} {now:?}");
    assert_eq!(e.call("layer_plus", &json!({"layer":l,"frame":5})).unwrap()["warp"]["keys"], json!([0.0, 5.0]));
    e.call("plus_clear", &json!({"layer":l,"what":"warp"})).unwrap(); assert!(e.doc.layers[0].plus.is_none());
}

#[test]
fn swing_follows_real_time_and_is_never_saved() {
    let mut e = eng(); let l = e.doc.layers[0].id; sq(&mut e, l, 100.0, 100.0, 100.0, 20.0, 0xFFFF0000, 0.0);
    let r = e.call("add_bone_world", &json!({"x0":100,"y0":110,"x1":120,"y1":110})).unwrap(); let a = r.as_u64().or(r["id"].as_u64()).unwrap();
    let r = e.call("add_bone_world", &json!({"parent":a,"x0":120,"y0":110,"x1":200,"y1":110})).unwrap(); let t = r.as_u64().or(r["id"].as_u64()).unwrap();
    e.doc.layer_mut(l).unwrap().bone = Some(t);
    e.doc.fx.push(serde_json::from_value(json!({"type":"spring","id":900,"bone":t,"stiffness":0.2,"damping":0.1,"gravity":0.0,"wind":0.0,"influence":1.0})).unwrap());
    let y = |e: &Engine| bb(&list(e, 0.0)[0].2);
    e.call("swing", &json!({"t":0.0})).unwrap(); let y0 = y(&e);
    e.call("pose", &json!({"frame":0,"bone":a,"x":100,"y":200,"mode":"move"})).unwrap(); e.call("swing", &json!({"t":0.05})).unwrap(); let y1 = y(&e);
    let mut far = 0.0f32; for i in 0..60 { e.call("swing", &json!({"t":0.05 + i as f32 / 24.0})).unwrap(); let b = y(&e); far = far.max((b[1] - y1[1]).abs()); }
    let rest = y(&e); e.call("swing", &json!({})).unwrap(); assert!(e.doc.live.is_none());
    assert!(y0 != y1 && far > 3.0, "ما اهتز: {far}"); let end = y(&e); assert!((rest[1] - end[1]).abs() < 2.0, "ما رجع لمكانه {rest:?} {end:?}");
}

/// الطبقة تحركت: اللاسو وصندوق التحديد وحدود الطبقة كلهم على المكان الظاهر مو القديم.
#[test]
fn selection_follows_a_moved_layer() {
    let mut e = eng(); let l = e.doc.layers[0].id; let id = sq(&mut e, l, 20.0, 20.0, 40.0, 40.0, 0xFFFF0000, 0.0);
    e.call("bodies_run", &json!({"bodies":[{"layer":l}],"to":47,"gravity":1400.0})).unwrap();
    let shown = bb(&list(&e, 47.0)[0].2); assert!(shown[1] > 300.0);
    let b = e.call("bbox", &json!({"frame":47.0,"layer":l,"ids":[id]})).unwrap(); let v = e.call("layer_box", &json!({"frame":47.0,"layer":l})).unwrap();
    for i in 0..4 { assert!((b[i].as_f64().unwrap() as f32 - shown[i]).abs() < 1.0, "{b} {shown:?}"); assert!((v[i].as_f64().unwrap() as f32 - shown[i]).abs() < 1.0, "{v}"); }
    assert_eq!(render::lasso(&e.doc, 47.0, l, &[(0.0, 300.0), (120.0, 300.0), (120.0, 420.0), (0.0, 420.0)]), vec![id]);
    assert!(render::lasso(&e.doc, 47.0, l, &[(0.0, 0.0), (120.0, 0.0), (120.0, 80.0), (0.0, 80.0)]).is_empty());
}

#[test]
fn pictures_bend_like_drawings() {
    // صورة (بلا خطوط): المنحني وخطوط السحب يثنون شبكتها، والإطار الأول يبقى مثل ما هو
    let mesh = |v: &[f32]| { let mut i = 1; while i < v.len() { let k = v[i]; if k == 6.0 { let n = ((v[i + 9] + 1.0) * (v[i + 10] + 1.0)) as usize; return Some((0..n).map(|j| (v[i + 11 + j * 2], v[i + 12 + j * 2])).collect::<Vec<_>>()); } i += if k == 2.0 { 4 } else if k == 5.0 { 8 } else if k == 1.0 { 15 } else { return None } } None };
    let mut e = eng(); e.doc.assets.push(serde_json::from_value(json!({"id":77,"name":"صورة","mime":"image/png","width":200,"height":200})).unwrap());
    let l = e.call("add_image_layer", &json!({"asset":77,"scale":1.0})).unwrap()["id"].as_u64().unwrap();
    e.call("warp_add", &json!({"layer":l,"loops":[[[100,100],[300,100]],[[100,300],[300,300]]]})).unwrap();
    let r = e.call("shape_points", &json!({"layer":l,"frame":0})).unwrap(); let mut p: Vec<[f32; 2]> = serde_json::from_value(r["warp"].clone()).unwrap();
    assert!(mesh(&render::draw_list(&e.doc, 0.0, None)).is_none(), "بلا سحب تبقى صورة عادية");
    let n = p.len(); for q in &mut p[n / 2..] { q[1] += 30.0; }
    e.call("shape_key", &json!({"layer":l,"what":"warp","at":20,"pts":p})).unwrap();
    if let Some(m) = mesh(&render::draw_list(&e.doc, 0.0, None)) { let b = bb(&m); assert!((b[1] - 100.0).abs() < 0.5 && (b[3] - 300.0).abs() < 0.5, "{b:?}"); }
    let b = bb(&mesh(&render::draw_list(&e.doc, 20.0, None)).unwrap()); assert!((b[1] - 100.0).abs() < 2.0 && (b[3] - 330.0).abs() < 3.0, "{b:?}");
    // وحركة الطبقة نفسها تشيل الصورة المثنية وياها
    e.call("exec", &json!({"op":"set_key","target":{"type":"layer","id":l},"channel":"x","frame":20,"value":50.0})).unwrap();
    let m = bb(&mesh(&render::draw_list(&e.doc, 20.0, None)).unwrap()); assert!((m[0] - b[0] - 50.0).abs() < 1.0, "{b:?} {m:?}");
}
