//! سحب كل عظمة بكل مثال لمواقع بعيدة جداً وبكل الأنماط: المحرك ما لازم ينهار ولا يطلع أرقام مو صالحة.
use risha_core::Engine;
use serde_json::json;

#[test]
fn dragging_every_bone_anywhere_never_breaks() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    let mut n = 0;
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map_or(true, |x| x != "risha") { continue; }
        let l = risha_core::io::decode(&std::fs::read(&p).unwrap()).unwrap();
        let (w, h) = (l.doc.width as f32, l.doc.height as f32);
        let frames = l.doc.frames.max(1);
        let ids: Vec<u64> = l.doc.bones.iter().map(|b| b.id).collect();
        let mut eng = Engine::new(l.doc);
        for (k, id) in ids.iter().enumerate().take(40) {
            for mode in ["rotate", "ik", "move"] {
                for (x, y) in [(w * 0.5, h * 0.5), (-5000.0, -5000.0), (w * 9.0, h * 9.0), (0.0, 0.0), (w * 0.3 + k as f32, h * 0.7)] {
                    for setup in [false, true] {
                        let f = ((k * 7) as u32 % frames) as f32;
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let _ = eng.call("pose", &json!({"frame": f, "bone": id, "x": x, "y": y, "mode": mode, "setup": setup}));
                            let dl = risha_core::render::draw_list(&eng.doc, f, None);
                            assert!(dl.iter().all(|v| v.is_finite()), "{p:?} قيم مو صالحة بعد سحب {id} ({mode})");
                        }));
                        assert!(r.is_ok(), "{p:?}: انهيار عند سحب العظمة {id} بنمط {mode} لـ({x},{y}) setup={setup}");
                        n += 1;
                    }
                }
            }
        }
    }
    assert!(n > 100);
}
