//! قياس سرعة المحرك: كم ملي ثانية تاخذ قائمة الرسم لكل إطار بأثقل المشاريع.
use std::time::Instant;
fn main() {
    let dir = std::env::args().nth(1).expect("dir");
    let mut rows = vec![];
    for e in std::fs::read_dir(&dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().map(|x| x != "risha").unwrap_or(true) { continue; }
        let (l, _) = match risha_core::io::open_with_recovery(&p) { Ok(x) => x, Err(_) => continue };
        let doc = &l.doc;
        let n = doc.frames.max(1);
        let t = Instant::now();
        let mut items = 0usize;
        for f in 0..n { items += risha_core::render::draw_list(doc, f as f32, None).len(); }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
        rows.push((ms, p.file_name().unwrap().to_string_lossy().to_string(), doc.layers.len(), items / n as usize));
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for r in rows.iter().take(12) { println!("{:7.3} ms/إطار  طبقات={:4}  أرقام={:8}  {}", r.0, r.2, r.3, r.1); }
    let avg: f64 = rows.iter().map(|r| r.0).sum::<f64>() / rows.len().max(1) as f64;
    println!("عدد المشاريع {}  المعدل {:.3} ms", rows.len(), avg);
}
