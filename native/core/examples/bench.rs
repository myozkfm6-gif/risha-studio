use std::time::Instant;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap();
    let (mut e, _) = risha_core::Engine::from_bytes(&bytes).unwrap();
    let name = a.get(2).cloned().unwrap_or("B2".into());
    let bone = e.doc.bones.iter().find(|b| b.name == name).map(|b| b.id).unwrap_or(e.doc.bones[0].id);
    println!("bones {} layers {}", e.doc.bones.len(), e.doc.layers.len());
    let (mut tp, mut ts, mut td, mut tj) = (0.0, 0.0, 0.0, 0.0);
    let n = 30;
    for i in 0..n {
        let t = Instant::now();
        let v = serde_json::json!({"frame": 5.0, "bone": bone, "x": 300.0 + i as f32 * 3.0, "y": 100.0, "mode": "rotate", "setup": false});
        e.call("pose", &v).unwrap();
        tp += t.elapsed().as_secs_f64();
        let t = Instant::now(); let s = e.summary(); ts += t.elapsed().as_secs_f64();
        let t = Instant::now(); let js = s.to_string(); tj += t.elapsed().as_secs_f64();
        let t = Instant::now(); let d = e.draw_list(5.0, None); td += t.elapsed().as_secs_f64();
        if i == 0 { println!("summary json {} KB, drawlist {} floats", js.len() / 1024, d.len()); }
    }
    let ms = |x: f64| x / n as f64 * 1000.0;
    println!("per move: pose {:.2} ms, summary {:.2} ms, json {:.2} ms, drawlist {:.2} ms", ms(tp), ms(ts), ms(tj), ms(td));
}
