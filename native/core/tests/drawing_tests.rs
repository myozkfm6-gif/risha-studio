//! رسمة على ورقة بضوه مايل: القص، المفاصل، والمشي.
use risha_core::raster::{decode_png, encode_png, Rgba};
use risha_core::Engine;
use serde_json::json;

fn photo() -> Rgba {
    let (w, h) = (600usize, 800usize); let mut px = vec![255u8; w * h * 4];
    // ورقة رمادية يغمگ ضوءها من جهة + خشونة
    for y in 0..h { for x in 0..w { let v = 210.0 - 70.0 * x as f32 / w as f32 + ((x * 7919 + y * 104729) % 13) as f32 - 6.0; for c in 0..3 { px[(y * w + x) * 4 + c] = (v - c as f32 * 5.0) as u8; } } }
    let mut line = |a: (f32, f32), b: (f32, f32)| { let n = 400; for i in 0..=n { let t = i as f32 / n as f32; let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t); for dy in -4i32..=4 { for dx in -4i32..=4 { if dx * dx + dy * dy <= 16 { let q = ((p.1 as i32 + dy) as usize * w + (p.0 as i32 + dx) as usize) * 4; for c in 0..3 { px[q + c] = 45; } } } } } };
    let ring: Vec<(f32, f32)> = (0..=40).map(|i| { let a = i as f32 * std::f32::consts::TAU / 40.0; (300.0 + 70.0 * a.cos(), 170.0 + 70.0 * a.sin()) }).collect();
    for q in ring.windows(2) { line(q[0], q[1]); }
    for q in [(240., 260.), (360., 260.), (360., 500.), (240., 500.), (240., 260.)].windows(2) { line(q[0], q[1]); }
    line((300., 240.), (300., 260.));
    line((240., 280.), (90., 360.)); line((360., 280.), (510., 360.));
    line((260., 500.), (240., 720.)); line((340., 500.), (360., 720.));
    Rgba { w: w as _, h: h as _, px }
}

#[test]
fn drawing_on_paper_walks() {
    let mut e = Engine::new(risha_core::model::Document::new("t", 900, 900, 24, 48));
    let png = encode_png(&photo()); let id = e.add_asset("ph", "image/png", 600, 800, png);
    let r = e.call("drawing_scan", &json!({"asset": id})).unwrap(); let j = r["joints"].as_array().unwrap().clone();
    assert_eq!(j.len(), 15); assert!(r["sure"].as_f64().unwrap() > 0.9);
    // مكان القص: الرسمة من x=86 و y=96
    let at = |n: &str| { let p = j.iter().find(|p| p["name"] == n).unwrap(); (p["x"].as_f64().unwrap() + 86.0, p["y"].as_f64().unwrap() + 96.0) };
    for (n, x, y) in [("head", 300., 96.), ("hand_l", 512., 361.), ("hand_r", 88., 361.), ("foot_l", 358., 700.), ("foot_r", 242., 700.), ("neck", 300., 250.)] { let p = at(n); assert!((p.0 - x).hypot(p.1 - y) < 28.0, "{n} {p:?}"); }
    // الورقة راحت والبدن بقى أبيض
    let cut = decode_png(&e.assets[&(r["asset"].as_u64().unwrap() as _)]).unwrap(); let px = |x: usize, y: usize| &cut.px[(y * cut.w as usize + x) * 4..][..4];
    assert_eq!(px(6, 6)[3], 0); let b = px(300 - 86, 400 - 96); assert!(b[3] == 255 && b[0] > 230, "{b:?}");
    let undo = e.doc.layers.len();
    let b = e.call("drawing_build", &json!({"asset": r["asset"], "joints": j})).unwrap(); assert_eq!(b["bones"], 13);
    let w = e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 40})).unwrap(); assert!(w["keys"].as_u64().unwrap() > 50 && w["warnings"].as_array().unwrap().is_empty(), "{w}");
    // نقاط اليد تتبع الساعد، ونقاط نص البدن ما تتبع الإيد
    let l = e.doc.layers.last().unwrap(); let m = l.image.as_ref().unwrap().mesh.as_ref().unwrap(); let bn = |n: &str| e.doc.bones.iter().find(|b| b.name == n).unwrap().id;
    let arms = [bn("عضد يسار"), bn("ساعد يسار"), bn("عضد يمين"), bn("ساعد يمين")]; let img = l.image.as_ref().unwrap();
    let to = |x: f32, y: f32| (img.x + (x - 86.0 - cut.w as f32 / 2.0) * img.sx, img.y + (y - 96.0 - cut.h as f32 / 2.0) * img.sy);
    let near = |x: f32, y: f32| { let q = to(x, y); let i = (0..m.rest.len()).min_by(|a, b| { let d = |i: usize| (m.rest[i][0] - q.0).hypot(m.rest[i][1] - q.1); d(*a).total_cmp(&d(*b)) }).unwrap(); m.skin[i] };
    assert_eq!(near(500., 355.).b0, bn("ساعد يسار")); assert!(!arms.contains(&near(300., 420.).b0)); assert_eq!(near(300., 150.).b0, bn("الرأس"));
    e.call("undo", &json!({})).unwrap(); e.call("undo", &json!({})).unwrap(); assert_eq!(e.doc.layers.len(), undo);
}

#[test]
fn blank_paper_is_an_error() {
    let mut e = Engine::new(risha_core::model::Document::new("t", 900, 900, 24, 48));
    let id = e.add_asset("p", "image/png", 200, 200, encode_png(&Rgba { w: 200, h: 200, px: vec![230; 200 * 200 * 4] }));
    assert!(e.call("drawing_scan", &json!({"asset": id})).is_err());
}
