//! عظام التحريك تظهر، الداخلية وعظام الاتجاه المخفي لا.
use risha_core::{bone_view, model::*};

fn layer(id: Id, bone: Id, on: bool) -> Layer {
    let mut l = Layer::new_draw(id, "ط");
    l.bone = Some(bone);
    l.visible = on;
    l
}

fn doc(show_side: bool) -> Document {
    let mut d = Document::new("t", 500, 500, 24, 24);
    let names = [(1, "root", None), (2, "torso", Some(1)), (3, "head", Some(2)), (4, "arm_upper_l", Some(2)), (5, "arm_lower_l", Some(4)), (6, "xq7", Some(5)),
        (11, "root", None), (12, "torso", Some(11)), (13, "head", Some(12))];
    for (id, n, p) in names {
        let mut b = Bone::new(id, n, p, 10.0, 10.0, 0.0, 40.0);
        b.owner = Some(if id < 10 { "امام" } else { "جانب" }.into());
        d.bones.push(b);
    }
    for (k, b) in [(100, 2), (101, 3), (102, 4), (103, 5), (104, 6)] { d.layers.push(layer(k, b, true)); }
    for (k, b) in [(110, 12), (111, 13)] { d.layers.push(layer(k, b, show_side)); }
    d.next_id = 200;
    d
}

#[test]
fn controls_only_and_hidden_direction() {
    let v = bone_view::view(&doc(false), 0.0);
    assert!(v.live.contains(&6) && !v.control.contains(&6), "العظمة المجهولة داخلية: {:?}", v);
    for k in [1, 2, 3, 4, 5] { assert!(v.control.contains(&k), "عظمة تحريك ناقصة {k}: {:?}", v); }
    assert!(v.live.iter().all(|k| *k < 10), "عظام الاتجاه المخفي ظاهرة: {:?}", v);
    assert!(bone_view::view(&doc(true), 0.0).live.contains(&13));
}

#[test]
fn unknown_rig_shows_everything() {
    let mut d = Document::new("t", 500, 500, 24, 24);
    for k in 1..=2 { d.bones.push(Bone::new(k, "q", None, 0.0, 0.0, 0.0, 20.0)); }
    let v = bone_view::view(&d, 0.0);
    assert_eq!(v.control, v.live);
    assert_eq!(v.live.len(), 2);
}
