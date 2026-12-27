//! الشخصية كلها تمشي على المسار المرسوم: كل طبقاتها المربوطة تتحرك سوه وقدميها على الخط.
use risha_core::{model::*, Engine};
use serde_json::json;

#[test]
fn whole_character_follows_drawn_line() {
    let mut d = Document::new("t", 600, 400, 24, 25);
    d.layers.clear();
    d.bones.push(Bone::new(50, "root", None, 0.0, 0.0, 0.0, 10.0));
    let line = |id: Id, pts: &[(f32, f32)]| Stroke { id, color: 0xFF000000, width: 2.0, brush: Brush::Marker, opacity: 1.0, points: pts.iter().map(|p| Pt { x: p.0, y: p.1, p: 1.0 }).collect(), fill: None, closed: false, skin: None, joints: None, flat_caps: false, gradient: None, shade: None, plus: None };
    for (id, y) in [(1, 100.0), (2, 140.0)] {
        let mut l = Layer::new_draw(id, "جسم");
        l.bone = Some(50);
        l.cells = vec![Cell { frame: 0, strokes: vec![line(10 + id, &[(40.0, y), (60.0, y + 40.0)])] }];
        d.layers.push(l);
    }
    let mut p = Layer::new_draw(3, "مسار الحركة");
    p.cells = vec![Cell { frame: 0, strokes: vec![line(20, &[(100.0, 300.0), (500.0, 300.0)])] }];
    d.layers.push(p);
    d.next_id = 100;
    let mut e = Engine::new(d);
    e.call("follow_path", &json!({"layer": 1, "path_layer": 3, "from": 0, "to": 24, "character": true})).unwrap();
    for (f, x) in [(0.0, 100.0), (12.0, 300.0), (24.0, 500.0)] {
        let pose = risha_core::anim::evaluate(&e.doc, f);
        // منتصف قدميها (٥٠، ١٨٠) يصير على الخط، والطبقتين بنفس الإزاحة
        for li in 0..2 {
            assert!((50.0 + pose.layer_move[li][0] - x).abs() < 2.0, "{f}: {:?}", pose.layer_move[li]);
            assert!((180.0 + pose.layer_move[li][1] - 300.0).abs() < 2.0, "{:?}", pose.layer_move[li]);
        }
        assert_eq!(pose.layer_move[2], [0.0, 0.0, 0.0, 1.0]);
    }
}
