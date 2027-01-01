use risha_core::studio_tools::*;
use risha_core::Engine;
use serde_json::json;

fn line(e: &mut Engine, layer: u64, frame: u32, color: u32, pts: &[(f32, f32)]) {
    let p: Vec<_> = pts.iter().map(|&(x, y)| json!({"x": x, "y": y, "p": 1.0})).collect();
    let s = json!({"id": 0, "color": color, "width": 3.0, "brush": "marker", "opacity": 1.0, "points": p});
    let stroke: risha_core::model::Stroke = serde_json::from_value(s).unwrap();
    e.exec(risha_core::command::Command::AddStrokes { layer, frame, strokes: vec![stroke] }).unwrap();
}

#[test]
fn palette_changes_every_frame_and_layer() {
    let mut e = Engine::new(risha_core::model::Document::new("t", 400, 400, 24, 48));
    let a = e.doc.layers.last().unwrap().id;
    line(&mut e, a, 0, 0xFFFF0000, &[(0.0, 0.0), (50.0, 0.0)]);
    line(&mut e, a, 5, 0xFFFF0000, &[(0.0, 10.0), (50.0, 10.0)]);
    line(&mut e, a, 5, 0xFF00FF00, &[(0.0, 20.0), (50.0, 20.0)]);
    let id = e.call("pal_add", &json!({"name": "القميص", "color": 0xFFFF0000u32})).unwrap()["id"].as_u64().unwrap();
    assert_eq!(e.call("pal_set", &json!({"id": id, "color": 0xFF0000FFu32})).unwrap()["shapes"], 2);
    // مرة ثانية: الربط بالمعرف مو باللون
    assert_eq!(e.call("pal_set", &json!({"id": id, "color": 0xFF112233u32})).unwrap()["shapes"], 2);
    let colors: Vec<u32> = e.doc.layers.iter().flat_map(|l| l.cells.iter()).flat_map(|c| c.strokes.iter().map(|s| s.color)).collect();
    assert_eq!(colors.iter().filter(|&&c| c == 0xFF112233).count(), 2);
    assert!(colors.contains(&0xFF00FF00));
    assert_eq!(e.call("pal_auto", &json!({})).unwrap()["added"], 1);
    assert_eq!(swatches(&e.doc).len(), 2);
}

#[test]
fn cleanup_removes_dust_hairs_and_closes_gaps() {
    let mut e = Engine::new(risha_core::model::Document::new("t", 400, 400, 24, 48));
    let a = e.doc.layers.last().unwrap().id;
    let c = 0xFF000000;
    line(&mut e, a, 0, c, &[(10.0, 10.0), (200.0, 10.0)]); // خط
    line(&mut e, a, 0, c, &[(100.0, 100.0), (101.0, 100.5)]); // غبار
    line(&mut e, a, 0, c, &[(50.0, 10.0), (55.0, 18.0)]); // شعيرة
    line(&mut e, a, 0, c, &[(150.0, 100.0), (150.0, 15.0)]); // فتحة 5 بكسل تحت الخط
    line(&mut e, a, 0, c, &[(30.0, 60.0), (30.0, 2.0)]); // ذيل 8 بكسل فوق الخط
    let r = e.call("drawing_clean", &json!({"scope": "all"})).unwrap();
    assert_eq!((r["dust"].as_u64(), r["hairs"].as_u64(), r["trimmed"].as_u64(), r["closed"].as_u64()), (Some(1), Some(1), Some(1), Some(1)), "{r}");
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers.last().unwrap().cells[0].strokes.len(), 5);
}

#[test]
fn scan_keeps_pencil_and_drops_paper() {
    let (w, h) = (300u32, 200u32);
    let mut px = vec![];
    for y in 0..h { for x in 0..w {
        // ورقة رمادية بظل متدرج + خط غامق + خط خفيف + نقطة غبار
        let paper = 235.0 - x as f32 * 0.15;
        let v = if y == 50 || y == 51 { 40.0 } else if y == 120 || y == 121 { paper - 45.0 } else if x == 250 && y == 170 { 60.0 } else { paper };
        px.extend_from_slice(&[v as u8, v as u8, v as u8, 255]);
    } }
    let img = risha_core::raster::Rgba { w, h, px };
    let a = |o: &risha_core::raster::Rgba, x: u32, y: u32| o.px[((y * w + x) * 4 + 3) as usize];
    let soft = clean_scan(&img, 0.1, false, 12);
    assert!(a(&soft, 100, 50) > 200 && a(&soft, 100, 120) > 100, "{} {}", a(&soft, 100, 50), a(&soft, 100, 120));
    assert_eq!((a(&soft, 100, 100), a(&soft, 290, 100), a(&soft, 250, 170)), (0, 0, 0));
    let hard = clean_scan(&img, 0.9, false, 12);
    assert!(a(&hard, 100, 50) > 150);
    assert_eq!(a(&hard, 100, 120), 0);
}
