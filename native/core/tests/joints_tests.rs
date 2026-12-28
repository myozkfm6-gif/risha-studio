//! مصلّح المفاصل: كوع ينعصر، كوع مشگوگ، وقطعتين بينهم فتحة.
use risha_core::model::*;
use risha_core::{joints, render, weights, Engine};
use serde_json::json;

fn arm(d: &mut Document) -> (Id, Id) {
    let (a, b) = (d.alloc(), d.alloc());
    let mk = |id, name: &str, parent, x, rot| Bone { id, name: name.into(), parent, x, y: if parent == None { 200.0 } else { 0.0 }, rot, sx: 1.0, sy: 1.0, length: 150.0, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None };
    d.bones.push(mk(a, "عضد", None, 100.0, 0.0));
    d.bones.push(mk(b, "ساعد", Some(a), 150.0, 0.0));
    (a, b)
}
fn tube(d: &mut Document, name: &str, x0: f32, x1: f32) -> Id {
    let (id, sid) = (d.alloc(), d.alloc());
    let mut l = Layer::new_draw(id, name);
    let n = ((x1 - x0) / 6.0) as usize;
    let mut points: Vec<Pt> = (0..=n).map(|i| Pt { x: x0 + (x1 - x0) * i as f32 / n as f32, y: 170.0, p: 1.0 }).collect();
    points.extend((0..=n).rev().map(|i| Pt { x: x0 + (x1 - x0) * i as f32 / n as f32, y: 230.0, p: 1.0 }));
    l.cells[0].strokes.push(Stroke { id: sid, color: 0xFF000000, width: 4.0, brush: Brush::Pen, opacity: 1.0, points, fill: Some(0xFFE0A070), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    d.layers.push(l); id
}
/// أقل سمك للذراع حول المفصل وهو ملوي 80 درجة
fn thick(d: &Document, bone: Id) -> f32 {
    let mut e = Engine::new(d.clone());
    e.call("exec", &json!({"op": "set_key", "target": {"type": "bone", "id": bone}, "channel": "rot", "frame": 0, "value": 1.4})).unwrap();
    let ctx = render::frame_ctx(&e.doc, 0.0); let i = e.doc.bone_index(bone).unwrap(); let c = (ctx.world[i].tx, ctx.world[i].ty);
    let l = e.doc.layers.iter().find(|l| l.name == "ذراع").unwrap();
    render::posed_points(&e.doc, &ctx, l, &l.cells[0].strokes[0]).iter().map(|p| (p.0 - c.0).hypot(p.1 - c.1)).fold(f32::MAX, f32::min)
}

#[test]
fn elbow_keeps_its_width() {
    let mut d = Document::new("t", 600, 400, 24, 24); d.layers.clear();
    let (a, b) = arm(&mut d); let l = tube(&mut d, "ذراع", 100.0, 400.0);
    weights::auto(&mut d, l, Some(&[a, b])).unwrap(); weights::smooth(&mut d, l, 6).unwrap();
    let still = render::posed_points(&d, &render::frame_ctx(&d, 0.0), &d.layers[0], &d.layers[0].cells[0].strokes[0]);
    let f = joints::scan(&d, None); assert_eq!(f.len(), 1, "{f:?}"); assert_eq!(f[0].kind, "pinch");
    let t0 = thick(&d, b);
    let r = joints::fix(&mut d, None); assert_eq!(r.len(), 1); assert!(r[0].after < 0.08, "{r:?}");
    let t1 = thick(&d, b); assert!(t0 < 26.0 && t1 > 28.5, "{t0} ← {t1}");
    assert!(joints::scan(&d, None).is_empty());
    let now = render::posed_points(&d, &render::frame_ctx(&d, 0.0), &d.layers[0], &d.layers[0].cells[0].strokes[0]);
    assert!(still.iter().zip(&now).all(|(a, b)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01), "الوقفة ما تتغير");
}

#[test]
fn hard_split_becomes_a_smooth_bend() {
    let mut d = Document::new("t", 600, 400, 24, 24); d.layers.clear();
    let (a, b) = arm(&mut d); tube(&mut d, "ذراع", 100.0, 400.0);
    let s = &mut d.layers[0].cells[0].strokes[0];
    // نقاط قليلة بعيدة + نصها على عظمة والنص على الثانية
    s.skin = Some(s.points.iter().map(|p| SkinW::two(if p.x < 262.0 { a } else { b }, 1.0, 0, 0.0)).collect());
    let f = joints::scan(&d, None); assert!(f.iter().any(|x| x.kind == "tear"), "{f:?}");
    let r = joints::fix(&mut d, None); assert!(r.iter().all(|x| x.after < 0.1), "{r:?}");
    assert!(thick(&d, b) > 27.0);
}

#[test]
fn separate_pieces_get_a_hidden_patch() {
    let mut d = Document::new("t", 600, 400, 24, 24); d.layers.clear();
    let (a, b) = arm(&mut d);
    let (u, f) = (tube(&mut d, "عضد", 100.0, 254.0), tube(&mut d, "ساعد", 246.0, 400.0));
    d.layer_mut(u).unwrap().bone = Some(a); d.layer_mut(f).unwrap().bone = Some(b);
    let s = joints::scan(&d, None); assert_eq!(s.len(), 1, "{s:?}"); assert_eq!(s[0].kind, "gap");
    let r = joints::fix(&mut d, None); assert_eq!(r.len(), 1); assert!(r[0].after < 0.05, "{r:?}");
    assert_eq!(d.layers.len(), 3); assert!(d.layers[0].name.starts_with(joints::PATCH)); assert_eq!(d.layers[0].cells[0].strokes[0].fill, Some(0xFFE0A070));
    assert!(joints::scan(&d, None).is_empty(), "الفحص الثاني نظيف");
}

/// الي يصير تلقائياً ويا بناء العظام: الكوع يتدور بلا ما تنضاف طبقة.
#[test]
fn soften_rounds_the_elbow_without_adding_layers() {
    let mut d = Document::new("t", 600, 400, 24, 24); d.layers.clear();
    let (a, b) = arm(&mut d); let l = tube(&mut d, "ذراع", 100.0, 400.0);
    weights::auto(&mut d, l, Some(&[a, b])).unwrap(); weights::smooth(&mut d, l, 6).unwrap();
    let before = thick(&d, b);
    assert_eq!(joints::soften(&mut d), 1);
    assert_eq!(d.layers.len(), 1);
    assert!(thick(&d, b) > before + 1.0, "الكوع بعده منعصر {before} {}", thick(&d, b));
    assert_eq!(joints::soften(&mut d), 0);
}
