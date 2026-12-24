//! قياس كلفة كل نداء بالواجهة على ملف ثقيل (بالملي ثانية).
use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    for f in &a[1..] {
        let bytes = std::fs::read(f).unwrap();
        let t0 = Instant::now();
        let (mut e, _) = risha_core::Engine::from_bytes(&bytes).unwrap();
        let open = t0.elapsed().as_secs_f64() * 1e3;
        let bone = e.doc.bones[e.doc.bones.len() / 3].id;
        println!("== {} bones {} layers {} smart {} open {open:.0}ms", f.rsplit('/').next().unwrap(), e.doc.bones.len(), e.doc.layers.len(), e.doc.smart_bones.len());
        let mut time = |n: &str, k: usize, g: &mut dyn FnMut(usize) -> usize| { let t = Instant::now(); let mut z = 0; for i in 0..k { z = g(i); } println!("  {n:16} {:8.2} ms  size {z}", t.elapsed().as_secs_f64() * 1e3 / k as f64); };
        time("draw_list", 8, &mut |i| e.draw_list(i as f32, None).len());
        time("evaluate", 8, &mut |i| risha_core::anim::evaluate(&e.doc, i as f32).locals.len());
        time("frame_ctx", 8, &mut |i| risha_core::render::frame_ctx(&e.doc, i as f32).world.len());
        time("summary", 5, &mut |_| e.summary().to_string().len());
        let have = e.call("summary_ui", &serde_json::json!({})).unwrap()["have"].clone();
        time("summary_ui same", 5, &mut |_| e.call("summary_ui", &serde_json::json!({"have": have})).unwrap().to_string().len());
        for (m, v) in [("controllers", serde_json::json!({"frame":0})), ("smart_state", serde_json::json!({"frame":0})), ("switch_state", serde_json::json!({"frame":0})), ("markers", serde_json::json!({})), ("skeleton_tree", serde_json::json!({})), ("characters", serde_json::json!({}))] {
            if e.call(m, &v).is_err() { println!("  {m} -"); continue; }
            time(m, 3, &mut |_| e.call(m, &v).unwrap().to_string().len());
        }
        e.call("begin", &serde_json::json!({})).unwrap();
        time("pose(drag)", 6, &mut |i| { e.call("pose", &serde_json::json!({"frame": 0.0, "bone": bone, "x": 300.0 + i as f32 * 3.0, "y": 100.0, "mode": "rotate", "setup": false})).unwrap(); 0 });
        time("commit", 1, &mut |_| { e.call("commit", &serde_json::json!({})).unwrap(); 0 });
        time("undo", 1, &mut |_| { e.call("undo", &serde_json::json!({})).unwrap(); 0 });
    }
}
