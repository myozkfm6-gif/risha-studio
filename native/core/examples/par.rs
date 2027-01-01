//! يتأكد أن الحساب بكل الأنوية يطلع نفس أرقام الخيط الواحد، ويقيس الفرق.
use std::time::Instant;
fn main() {
    let (mut a, mut b, mut frames) = (0.0, 0.0, 0);
    for f in std::env::args().skip(1) {
        let Ok((e, _)) = risha_core::Engine::from_bytes(&std::fs::read(&f).unwrap()) else { println!("ما انفتح {f}"); continue };
        let (mut x, mut y) = (0.0, 0.0);
        for k in [-1.0, 0.0, 3.0, 7.0, 12.0, 19.0, 33.0] {
            risha_core::render::set_serial(true); let t = Instant::now(); let one = e.draw_list(k, None); x += t.elapsed().as_secs_f64();
            risha_core::render::set_serial(false); let t = Instant::now(); let all = e.draw_list(k, None); y += t.elapsed().as_secs_f64();
            assert!(one.len() == all.len() && one.iter().zip(&all).all(|(p, q)| p.to_bits() == q.to_bits()), "{f} إطار {k} يختلف");
            frames += 1;
        }
        if x > 0.007 { println!("{:40} {:.2} -> {:.2} ms", f.rsplit('/').next().unwrap(), x / 7.0 * 1e3, y / 7.0 * 1e3); }
        a += x; b += y;
    }
    println!("{frames} إطار مطابق. المجموع {:.0} -> {:.0} ms", a * 1e3, b * 1e3);
}
