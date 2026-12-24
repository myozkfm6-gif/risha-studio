use std::time::Instant;
fn main() {
    for f in std::env::args().skip(1) {
        let bytes = std::fs::read(&f).unwrap();
        let t = Instant::now(); let (mut e, _) = risha_core::Engine::from_bytes(&bytes).unwrap(); let load = t.elapsed().as_secs_f64() * 1e3;
        let n = e.doc.frames.min(120); let (mut sum, mut mx, mut fl) = (0.0f64, 0.0f64, 0usize);
        for k in 0..n { let t = Instant::now(); let d = e.draw_list(k as f32, None); let x = t.elapsed().as_secs_f64() * 1e3; sum += x; mx = mx.max(x); fl = fl.max(d.len()); }
        let t = Instant::now(); let s = e.summary().to_string(); let sm = t.elapsed().as_secs_f64() * 1e3;
        let t = Instant::now(); let j = serde_json::to_vec(&e.doc).unwrap(); let js = t.elapsed().as_secs_f64() * 1e3;
        println!("{:<34} load {:7.0} draw {:6.2} max {:6.2} floats {:7} summary {:6.2} ({}K) docjson {:6.1} ({}K) file {}K", std::path::Path::new(&f).file_stem().unwrap().to_string_lossy(), load, sum / n.max(1) as f64, mx, fl, sm, s.len() / 1024, js, j.len() / 1024, bytes.len() / 1024);
    }
}
