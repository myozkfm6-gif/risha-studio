use risha_core::{anim, foot_lock, model::*, rig};

/// رجلين (فخذ وساق) ورسم عليهم، والجذر يزحف لليمين: بدون قفل القدم تتزحلق.
fn doc() -> Document {
    let mut d = Document::new("t", 600, 600, 24, 12);
    let down = std::f32::consts::FRAC_PI_2;
    let mut bone = |id, n: &str, p, x, y, rot, len| d.bones.push(Bone::new(id, n, p, x, y, rot, len));
    bone(1, "root", None, 200.0, 300.0, 0.0, 10.0);
    bone(2, "thigh_l", Some(1), 0.0, 0.0, down - 0.3, 100.0);
    bone(3, "shin_l", Some(2), 100.0, 0.0, 0.6, 100.0);
    for (k, b) in [(20, 2), (21, 3)] {
        let mut l = Layer::new_draw(k, "ط"); l.bone = Some(b);
        l.cells[0].strokes.push(Stroke { id: k + 10, color: 0xFF000000, width: 4.0, brush: Brush::Pen, opacity: 1.0, points: vec![Pt { x: 200.0, y: 320.0, p: 1.0 }, Pt { x: 210.0, y: 420.0, p: 1.0 }], fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None });
        d.layers.push(l);
    }
    d.tracks.push(Track { target: Target::Bone(1), channel: Channel::X, keys: vec![Key { frame: 0.0, value: 200.0, interp: Interp::Linear }, Key { frame: 11.0, value: 222.0, interp: Interp::Linear }] });
    d.next_id = 100;
    d
}

fn ankle(d: &Document, f: f32) -> f32 {
    let w = rig::world(d, &anim::evaluate(d, f).locals);
    w[d.bone_index(3).unwrap()].apply(100.0, 0.0).0
}

#[test]
fn planted_foot_stays_while_the_body_moves() {
    let mut d = doc();
    assert!((ankle(&d, 11.0) - ankle(&d, 0.0)).abs() > 15.0);
    let r = foot_lock::apply(&mut d, 0, 11).unwrap();
    assert!(r.planted >= 1 && r.before > 15.0 && r.after < 1.0, "{r:?}");
    for f in 1..12 { assert!((ankle(&d, f as f32) - ankle(&d, 0.0)).abs() < 1.0, "إطار {f}: {}", ankle(&d, f as f32) - ankle(&d, 0.0)); }
    assert!(foot_lock::apply(&mut d, 5, 5).is_err());
}
