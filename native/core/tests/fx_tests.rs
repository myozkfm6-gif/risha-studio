//! اختبارات الفيزياء والمؤثرات: النوابض، النظر، الاهتزاز، التمطيط، تثبيت IK، الجسيمات، الكاميرا والعمق، والتراجع.
use risha_core::anim;
use risha_core::fx::{Camera, Fx, Particles};
use risha_core::model::*;
use risha_core::render;
use risha_core::Engine;
use serde_json::json;

fn bone(doc: &mut Document, name: &str, parent: Option<Id>, x: f32, y: f32, rot: f32, len: f32) -> Id {
    let id = doc.alloc();
    doc.bones.push(Bone { id, name: name.into(), parent, x, y, rot, sx: 1.0, sy: 1.0, length: len, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
    id
}

fn key(doc: &mut Document, t: Target, ch: Channel, f: f32, v: f32) {
    match doc.tracks.iter_mut().find(|x| x.target == t && x.channel == ch) {
        Some(tr) => tr.keys.push(Key { frame: f, value: v, interp: Interp::Linear }),
        None => doc.tracks.push(Track { target: t, channel: ch, keys: vec![Key { frame: f, value: v, interp: Interp::Linear }] }),
    }
}

/// جسم يتحرك يمين ويسار وله ذيل من عظمتين.
fn tail_rig() -> (Document, Id, Id, Id) {
    let mut d = Document::new("fx", 400, 300, 24, 96);
    let root = bone(&mut d, "body", None, 100.0, 150.0, 0.0, 60.0);
    let t1 = bone(&mut d, "tail_1", Some(root), 0.0, 0.0, std::f32::consts::PI, 40.0);
    let t2 = bone(&mut d, "tail_2", Some(t1), 40.0, 0.0, 0.0, 40.0);
    key(&mut d, Target::Bone(root), Channel::Y, 0.0, 150.0);
    key(&mut d, Target::Bone(root), Channel::Y, 12.0, 60.0);
    key(&mut d, Target::Bone(root), Channel::Y, 24.0, 60.0);
    (d, root, t1, t2)
}

#[test]
fn spring_lags_overshoots_and_settles() {
    let (mut d, _root, t1, t2) = tail_rig();
    let plain = anim::evaluate(&d, 14.0);
    for b in [t1, t2] {
        d.fx.push(Fx::Spring { id: 0, bone: b, stiffness: 0.15, damping: 0.15, gravity: 0.0, wind: 0.0, influence: 1.0, collide: false });
    }
    let i1 = d.bone_index(t1).unwrap();
    let moving = anim::evaluate(&d, 14.0);
    assert!((moving.locals[i1].rot - plain.locals[i1].rot).abs() > 0.05, "الذيل لازم يتأخر وقت الحركة");
    // حتمي: نفس الإطار = نفس النتيجة، حتى بعد حساب إطارات ثانية.
    let _ = anim::evaluate(&d, 60.0);
    let again = anim::evaluate(&d, 14.0);
    assert_eq!(moving.locals[i1].rot, again.locals[i1].rot);
    // بعد ما يوقف الجسم بفترة يرجع الذيل تقريباً لمكانه.
    let rest = anim::evaluate(&d, 90.0);
    assert!((rest.locals[i1].rot - plain.locals[i1].rot).abs() < 0.03, "{}", rest.locals[i1].rot - plain.locals[i1].rot);
    // الجاذبية تنزّل الذيل الأفقي.
    let mut g = d.clone();
    for f in g.fx.iter_mut() {
        if let Fx::Spring { gravity, .. } = f {
            *gravity = 2.0;
        }
    }
    let w = risha_core::rig::world(&g, &anim::evaluate(&g, 80.0).locals);
    let w0 = risha_core::rig::world(&d, &anim::evaluate(&d, 80.0).locals);
    let tip = |w: &[risha_core::geom::Affine], d: &Document| w[d.bone_index(t2).unwrap()].apply(40.0, 0.0).1;
    assert!(tip(&w, &g) > tip(&w0, &d) + 5.0, "الجاذبية تنزّل طرف الذيل");
}

#[test]
fn look_at_copy_wiggle_squash() {
    let (mut d, root, t1, _t2) = tail_rig();
    let eye = bone(&mut d, "eye", Some(root), 10.0, -20.0, 0.0, 10.0);
    let target = bone(&mut d, "target", None, 100.0, 0.0, 0.0, 5.0);
    d.fx.push(Fx::LookAt { id: 0, bone: eye, target, offset: 0.0, influence: 1.0, delay: 0.0 });
    let p = anim::evaluate(&d, 0.0);
    let w = risha_core::rig::world(&d, &p.locals);
    let e = d.bone_index(eye).unwrap();
    let (ox, oy) = w[e].apply(0.0, 0.0);
    let want = (0.0 - oy).atan2(100.0 - ox);
    assert!(risha_core::geom::wrap_angle(w[e].angle() - want).abs() < 1e-3, "العين تباوع على الهدف");

    d.fx.clear();
    d.fx.push(Fx::Wiggle { id: 1, bone: t1, channel: Channel::Rot, amp: 0.3, freq: 1.0, seed: 3 });
    let a = anim::evaluate(&d, 3.0).locals[d.bone_index(t1).unwrap()].rot;
    let b = anim::evaluate(&d, 9.0).locals[d.bone_index(t1).unwrap()].rot;
    assert!((a - b).abs() > 1e-3 && (a - std::f32::consts::PI).abs() < 0.31);

    d.fx.clear();
    d.fx.push(Fx::CopyRot { id: 2, bone: t1, source: target, factor: 0.5, offset: 0.0, delay: 0.0 });
    key(&mut d, Target::Bone(target), Channel::Rot, 0.0, 0.0);
    key(&mut d, Target::Bone(target), Channel::Rot, 10.0, 1.0);
    let r = anim::evaluate(&d, 10.0).locals[d.bone_index(t1).unwrap()].rot;
    assert!((r - (std::f32::consts::PI + 0.5)).abs() < 1e-3);

    d.fx.clear();
    d.fx.push(Fx::Squash { id: 3, bone: root, amount: 0.2 });
    let fast = anim::evaluate(&d, 6.0).locals[d.bone_index(root).unwrap()];
    let still = anim::evaluate(&d, 20.0).locals[d.bone_index(root).unwrap()];
    assert!(fast.sx > 1.1 && (fast.sx * fast.sy - 1.0).abs() < 1e-3, "يتمطط ويحفظ الحجم");
    assert!((still.sx - 1.0).abs() < 1e-4);
}

#[test]
fn ik_pin_keeps_foot_on_target() {
    let mut d = Document::new("leg", 400, 400, 24, 24);
    let hip = bone(&mut d, "hip", None, 200.0, 100.0, std::f32::consts::FRAC_PI_2, 80.0);
    let knee = bone(&mut d, "shin", Some(hip), 80.0, 0.0, 0.0, 80.0);
    let foot = bone(&mut d, "foot_target", None, 230.0, 240.0, 0.0, 5.0);
    d.ik_chains.push(IkChain { id: 99, name: "leg".into(), bones: vec![hip, knee], bend: 1.0 });
    d.fx.push(Fx::IkPin { id: 0, chain: 99, target: foot, blend: vec![], pole: None });
    key(&mut d, Target::Bone(hip), Channel::Y, 0.0, 100.0);
    key(&mut d, Target::Bone(hip), Channel::Y, 12.0, 130.0);
    for f in [0.0, 6.0, 12.0] {
        let w = risha_core::rig::world(&d, &anim::evaluate(&d, f).locals);
        let (x, y) = w[d.bone_index(knee).unwrap()].apply(80.0, 0.0);
        assert!((x - 230.0).abs() < 1.0 && (y - 240.0).abs() < 1.0, "frame {f}: ({x},{y})");
    }
}

#[test]
fn particles_camera_parallax_render() {
    let mut d = Document::new("scene", 320, 240, 24, 48);
    let sky = d.layers[0].id;
    let sid = d.alloc();
    d.layers[0].cells[0].strokes.push(Stroke { id: sid, color: 0, width: 0.0, brush: Brush::Pen, opacity: 1.0,
        points: vec![Pt { x: 10.0, y: 10.0, p: 1.0 }, Pt { x: 50.0, y: 10.0, p: 1.0 }, Pt { x: 50.0, y: 50.0, p: 1.0 }], fill: Some(0xFF3366CC), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
    for preset in risha_core::fx::PRESETS {
        let mut s = d.clone();
        s.fx.push(Fx::Particles(Particles { id: 0, preset: preset.into(), layer: None, bone: None, area: [0.0; 4], rate: 0.0, size: 1.0, speed: 1.0, color: 0, seed: 1, range: [0.0, 0.0] }));
        let a = render::draw_list(&s, 20.0, None);
        let b = render::draw_list(&s, 21.0, None);
        assert!(a[0] > 2.0, "{preset}: ماكو جسيمات");
        assert_ne!(a, b, "{preset}: الجسيمات لازم تتحرك");
        assert_eq!(a, render::draw_list(&s, 20.0, None), "{preset}: حتمي");
    }
    // كاميرا تتحرك: الطبقة العادية تنزاح، وطبقة بعمق 0 تبقى ثابتة.
    let base = render::draw_list(&d, 5.0, None);
    let mut c = d.clone();
    c.camera = Some(Camera { x: 0.0, y: 0.0, zoom: 1.0, rot: 0.0 });
    key(&mut c, Target::Camera, Channel::X, 0.0, 0.0);
    key(&mut c, Target::Camera, Channel::X, 10.0, 40.0);
    let moved = render::draw_list(&c, 5.0, None);
    assert_ne!(base, moved);
    c.fx.push(Fx::Parallax { id: 0, layer: sky, depth: 0.0 });
    assert_eq!(base, render::draw_list(&c, 5.0, None), "العمق 0 ثابت مع الشاشة");
    // اهتزاز الكاميرا داخل مداه فقط.
    let mut s = d.clone();
    s.fx.push(Fx::Shake { id: 5, from: 10.0, to: 20.0, amp: 8.0, freq: 12.0 });
    assert_eq!(base, render::draw_list(&s, 5.0, None));
    assert_ne!(render::draw_list(&d, 12.0, None), render::draw_list(&s, 12.0, None));
}

#[test]
fn engine_commands_undo_and_auto_physics() {
    let (d, _root, t1, t2) = tail_rig();
    let mut e = Engine::new(d);
    let r = e.call("auto_physics", &json!({})).unwrap();
    assert_eq!(r["added"], 2);
    assert_eq!(e.doc.fx.len(), 2);
    assert!(e.doc.fx.iter().all(|f| f.id() != 0));
    e.call("undo", &json!({})).unwrap();
    assert!(e.doc.fx.is_empty());
    // مؤثر على عظمة غير موجودة يُرفض.
    assert!(e.call("exec", &json!({"op": "replace_fx", "fx": [{"type": "spring", "bone": 9999}]})).is_err());
    e.call("exec", &json!({"op": "replace_fx", "fx": [{"type": "spring", "bone": t2}], "camera": {"zoom": 1.5}})).unwrap();
    assert_eq!(e.doc.camera.as_ref().unwrap().zoom, 1.5);
    // حذف العظمة يشيل المؤثر، والتراجع يرجعه.
    e.call("exec", &json!({"op": "remove_bone", "id": t2})).unwrap();
    assert!(e.doc.fx.is_empty());
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.fx.len(), 1);
    // يتحفظ ويرجع من الملف.
    let bytes = risha_core::io::encode(&e.doc, &Default::default(), "test").unwrap();
    let back = risha_core::io::decode(&bytes).unwrap();
    assert_eq!(back.doc.fx, e.doc.fx);
    assert_eq!(back.doc.camera, e.doc.camera);
    let _ = t1;
}

/// نطّة قوية كلش بعظمة قصيرة (شعر): الانثناء يبقى بحدود معقولة وما ينقلب، بأي إطار.
#[test]
fn hard_jump_never_flips_hair() {
    let mut d = Document::new("fx", 400, 900, 24, 60);
    let head = bone(&mut d, "head", None, 100.0, 700.0, -1.57, 60.0);
    let hair = bone(&mut d, "hair", Some(head), 60.0, 0.0, 0.0, 12.0);
    for f in 0..60 { key(&mut d, Target::Bone(head), Channel::Y, f as f32, if (f / 5) % 2 == 0 { 700.0 } else { 200.0 }); }
    d.fx.push(Fx::Spring { id: 0, bone: hair, stiffness: 0.2, damping: 0.2, gravity: 0.0, wind: 0.0, influence: 1.0, collide: false });
    let hi = d.bones.iter().position(|b| b.id == hair).unwrap();
    let mut most = 0.0f32;
    for f in 0..60 { most = most.max(anim::evaluate(&d, f as f32).locals[hi].rot.abs()); }
    assert!(most > 0.1 && most <= 0.4 + 1e-3, "أكبر انثناء {most}");
}
