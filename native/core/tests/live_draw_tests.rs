//! الرسم الحي: صورة مرسومة هنا بالكود (أشكال معروفة مكانها ولونها) ← الأجزاء والألوان والخطوط والمفاصل لازم تطلع مثلها.
use risha_core::{io, live::{self, Opt, JOB}, model::*, raster::{encode_png, Rgba}, Engine};
use serde_json::{json, Value};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// التقدم والإيقاف مشترك لكل البرنامج: اختبار واحد بالمرة.
static ONE: Mutex<()> = Mutex::new(());
fn one() -> MutexGuard<'static, ()> { let g = ONE.lock().unwrap_or_else(|e| e.into_inner()); JOB.start(); g }

type C = [u8; 3];
const SKIN: C = [240, 190, 150]; const HAIR: C = [150, 70, 40]; const SHIRT: C = [60, 140, 210]; const PANTS: C = [70, 90, 60]; const SHOE: C = [170, 50, 50]; const INK: C = [20, 18, 24]; const BG: C = [250, 250, 250];

/// لوحة بثلاث أضعاف الدقة، تنزل ناعمة.
struct Pic { w: usize, h: usize, px: Vec<C> }
impl Pic {
    fn new(w: usize, h: usize) -> Pic { Pic { w: w * 3, h: h * 3, px: vec![BG; w * h * 9] } }
    fn put(&mut self, f: impl Fn(f32, f32) -> Option<C>) { for y in 0..self.h { for x in 0..self.w { if let Some(c) = f((x as f32 + 0.5) / 3.0, (y as f32 + 0.5) / 3.0) { self.px[y * self.w + x] = c; } } } }
    /// بيضوي بحد أسود.
    fn oval(&mut self, c: (f32, f32), r: (f32, f32), fill: C, line: f32) { self.put(|x, y| { let d = ((x - c.0) / r.0).hypot((y - c.1) / r.1); let e = (d - 1.0) * r.0.min(r.1); if e < -line { Some(fill) } else if e < 0.0 { Some(INK) } else { None } }); }
    /// مضلع بحد أسود.
    fn poly(&mut self, p: &[(f32, f32)], fill: C, line: f32) { self.put(|x, y| { let inside = risha_core::geom::point_in_polygon(x, y, p); let d = (0..p.len()).map(|i| seg((x, y), p[i], p[(i + 1) % p.len()])).fold(f32::MAX, f32::min); if d < line * 0.5 { Some(INK) } else if inside { Some(fill) } else { None } }); }
    fn line(&mut self, p: &[(f32, f32)], w: f32) { self.put(|x, y| if p.windows(2).any(|s| seg((x, y), s[0], s[1]) < w * 0.5) { Some(INK) } else { None }); }
    fn image(&self) -> Rgba { let (w, h) = (self.w / 3, self.h / 3); let mut px = Vec::with_capacity(w * h * 4); for y in 0..h { for x in 0..w { let mut s = [0u32; 3]; for b in 0..3 { for a in 0..3 { for c in 0..3 { s[c] += self.px[(y * 3 + b) * self.w + x * 3 + a][c] as u32; } } } px.extend(s.map(|v| (v / 9) as u8)); px.push(255); } } Rgba { w: w as u32, h: h as u32, px } }
}
fn seg(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 { let d = (b.0 - a.0, b.1 - a.1); let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0); (p.0 - a.0 - d.0 * t).hypot(p.1 - a.1 - d.1 * t) }

/// ولد واگف من گدام: شعر ووجه وعيون وأنف وفم، قميص بأكمام، إيدين، بنطلون، أحذية.
fn boy() -> &'static Rgba {
    static B: OnceLock<Rgba> = OnceLock::new(); B.get_or_init(|| {
        let mut p = Pic::new(700, 1100); let l = 5.0;
        for m in [false, true] { let f = |x: f32| if m { 700.0 - x } else { x }; let q = |v: &[(f32, f32)]| v.iter().map(|a| (f(a.0), a.1)).collect::<Vec<_>>();
            p.poly(&q(&[(205., 560.), (245., 560.), (240., 690.), (205., 690.)]), SKIN, l); // ساعد وكف
            p.oval((f(222.), 715.), (27., 32.), SKIN, l);
            p.poly(&q(&[(275., 760.), (347., 760.), (345., 990.), (290., 990.)]), PANTS, l);
            p.poly(&q(&[(285., 990.), (347., 990.), (347., 1035.), (240., 1035.), (250., 1005.)]), SHOE, l); }
        p.poly(&[(322., 400.), (378., 400.), (378., 460.), (322., 460.)], SKIN, l);
        p.poly(&[(280., 440.), (420., 440.), (430., 770.), (270., 770.)], SHIRT, l);
        for m in [false, true] { let f = |x: f32| if m { 700.0 - x } else { x }; p.poly(&[(f(285.), 442.), (f(283.), 480.), (f(255.), 575.), (f(195.), 565.), (f(235.), 460.)], SHIRT, l); }
        p.oval((350., 170.), (165., 140.), HAIR, l);
        p.oval((350., 270.), (140., 145.), SKIN, l);
        for x in [295., 405.] { p.oval((x, 255.), (34., 40.), [255, 255, 255], 4.0); p.oval((x + 6., 260.), (11., 14.), INK, 2.0); }
        p.line(&[(350., 290.), (362., 318.), (346., 322.)], 4.0);
        p.line(&[(310., 355.), (335., 368.), (365., 368.), (392., 354.)], 5.0);
        p.image()
    })
}
fn opt() -> Opt { Opt { size: 900, ..Opt::default() } }
/// نتيجة الولد: نحللها مرة وحدة.
fn done() -> &'static (Document, Vec<u8>) { static D: OnceLock<(Document, Vec<u8>)> = OnceLock::new(); D.get_or_init(|| { let im = live::run("ولد", &encode_png(boy()), &opt()).unwrap(); let b = io::encode(&im.doc, &im.assets, "t").unwrap(); (im.doc, b) }) }
fn note(d: &Document) -> Value { serde_json::from_str(&d.meta["live_draw"]).unwrap() }
fn part<'a>(d: &'a Document, k: &str) -> &'a Layer { d.layers.iter().find(|l| l.part.as_deref() == Some(k)).unwrap_or_else(|| panic!("ماكو {k}: {:?}", d.layers.iter().map(|l| l.part.clone().unwrap_or_default()).collect::<Vec<_>>())) }
/// الحدود بإحداثيات الصورة الأصلية (700×1100).
fn bounds(d: &Document, l: &Layer) -> [f32; 4] { let k = 700.0 / d.width as f32; l.cells[0].strokes.iter().filter(|s| s.opacity > 0.0).flat_map(|s| &s.points).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.x * k), b[1].min(p.y * k), b[2].max(p.x * k), b[3].max(p.y * k)]) }
fn near(b: [f32; 4], w: [f32; 4], t: f32, n: &str) { assert!((0..4).all(|i| (b[i] - w[i]).abs() < t), "{n}: {b:?} والمتوقع {w:?}"); }
fn fill_of(l: &Layer) -> C { let s = l.cells[0].strokes.iter().filter(|s| s.fill.is_some()).max_by(|a, b| { let q = |s: &Stroke| { let b = s.points.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]); (b[2] - b[0]) * (b[3] - b[1]) }; q(a).total_cmp(&q(b)) }).unwrap(); let c = s.fill.unwrap(); [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
fn same(a: C, b: C, n: &str) { assert!((0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= 3), "{n}: {a:?} والأصل {b:?}"); }

#[test]
fn it_reads_png_jpg_webp_and_transparent_pictures() {
    let _g = one(); let o = Opt { size: 500, ..Opt::default() };
    for (n, b) in [("jpg", &include_bytes!("data/live_boy.jpg")[..]), ("webp", &include_bytes!("data/live_boy.webp")[..])] { let im = live::run(n, b, &opt()).unwrap_or_else(|e| panic!("{n}: {e}")); part(&im.doc, "head"); let s = &note(&im.doc)["score"]; assert!(s["color"].as_f64().unwrap() > 0.85, "{n}: {s}"); }
    // خلفية شفافة: ما تصير طبقة
    let mut c = Rgba { w: boy().w, h: boy().h, px: boy().px.clone() }; let clear = |p: &[u8]| p[0] > 246 && p[1] > 246 && p[2] > 246; let (w, h) = (c.w as usize, c.h as usize); let mut q = vec![0usize]; let mut seen = vec![false; w * h]; seen[0] = true;
    while let Some(i) = q.pop() { c.px[i * 4 + 3] = 0; let (x, y) = (i % w, i / w); for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] { if ok && !seen[j] && clear(&c.px[j * 4..]) { seen[j] = true; q.push(j); } } }
    let im = live::run("شفاف", &encode_png(&c), &opt()).unwrap(); part(&im.doc, "head"); part(&im.doc, "torso");
    // مو صورة، وصورة أصغر من اللازم: رسالة مو طيحة
    assert!(live::run("x", b"hello there, not an image", &o).is_err());
    assert!(live::run("x", &encode_png(&Rgba { w: 8, h: 8, px: vec![90; 256] }), &o).is_err());
    // لون واحد بدون شي: ما يطيح
    let _ = live::run("x", &encode_png(&Rgba { w: 200, h: 200, px: vec![255; 160000] }), &o);
}

#[test]
fn outlines_become_editable_paths_with_their_width() {
    let _g = one(); let d = &done().0; let k = 700.0 / d.width as f32; let n = note(d); assert!((n["line_width"].as_f64().unwrap() - 5.0).abs() < 1.0, "{n}");
    let lines: Vec<&Stroke> = d.layers.iter().filter(|l| l.visible).flat_map(|l| &l.cells[0].strokes).filter(|s| s.fill.is_none() && s.points.len() > 1).collect(); assert!(lines.len() > 10, "{}", lines.len());
    let dark = lines.iter().filter(|s| (s.color >> 16 & 255) < 60 && (s.color >> 8 & 255) < 60 && (s.color & 255) < 60).count(); assert_eq!(dark, lines.len());
    // الفم: خط مفتوح بمكانه وسمكه، ونقاطه قليلة حتى ينعدل بالإيد
    let m = part(d, "mouth").cells[0].strokes.iter().filter(|s| s.fill.is_none()).max_by_key(|s| s.points.len()).unwrap(); near(bounds(d, part(d, "mouth")), [310., 354., 392., 368.], 6.0, "الفم"); assert!((m.width * k - 5.0).abs() < 1.5, "{}", m.width * k); assert!(m.points.len() < 60);
}

#[test]
fn palette_holds_the_real_colours() {
    let _g = one(); let d = &done().0; let pal: Vec<C> = note(d)["palette"].as_array().unwrap().iter().map(|v| { let c = u32::from_str_radix(&v.as_str().unwrap()[1..], 16).unwrap(); [(c >> 16) as u8, (c >> 8) as u8, c as u8] }).collect();
    for (n, c) in [("بشرة", SKIN), ("شعر", HAIR), ("قميص", SHIRT), ("بنطلون", PANTS), ("حذاء", SHOE), ("حبر", INK)] { assert!(pal.iter().any(|p| (0..3).all(|i| (p[i] as i32 - c[i] as i32).abs() <= if n == "حبر" { 14 } else { 3 })), "{n} ناقص: {pal:?}"); }
    assert!(pal.len() <= 12, "ألوان من الخيال: {pal:?}");
}

#[test]
fn face_parts_are_separate_layers_in_place() {
    let _g = one(); let d = &done().0;
    same(fill_of(part(d, "head")), SKIN, "الوجه"); near(bounds(d, part(d, "eye_r")), [261., 215., 329., 295.], 8.0, "عين يمين"); near(bounds(d, part(d, "eye_l")), [371., 215., 439., 295.], 8.0, "عين يسار");
    let b = bounds(d, part(d, "pupil_r")); near(b, [290., 246., 312., 274.], 6.0, "بؤبؤ"); near(bounds(d, part(d, "nose")), [346., 290., 362., 322.], 7.0, "الأنف"); part(d, "mouth");
}

#[test]
fn clothes_and_limbs_are_split() {
    let _g = one(); let d = &done().0; same(fill_of(part(d, "torso")), SHIRT, "القميص"); part(d, "neck");
    for s in ["l", "r"] { same(fill_of(part(d, &format!("arm_upper_{s}"))), SHIRT, "الكم"); same(fill_of(part(d, &format!("hand_{s}"))), SKIN, "الكف"); same(fill_of(part(d, &format!("leg_{s}"))), PANTS, "الرجل"); same(fill_of(part(d, &format!("foot_{s}"))), SHOE, "الحذاء"); }
    let (l, r) = (bounds(d, part(d, "leg_l")), bounds(d, part(d, "leg_r"))); assert!(l[0] > r[2] - 12.0, "الرجلين منفصلات: {l:?} {r:?}");
}

#[test]
fn hair_and_its_locks() {
    let _g = one(); same(fill_of(part(&done().0, "hair")), HAIR, "الشعر");
    // خصلة نازلة على الخد مفصولة بخط: طبقة لحالها
    let mut p = Pic { w: 2100, h: 3300, px: vec![BG; 2100 * 3300] }; let b = boy(); for y in 0..3300 { for x in 0..2100 { let i = (y / 3 * 700 + x / 3) * 4; p.px[y * 2100 + x] = [b.px[i], b.px[i + 1], b.px[i + 2]]; } }
    p.poly(&[(190., 150.), (235., 170.), (222., 330.), (200., 385.), (176., 300.)], HAIR, 5.0);
    let d = live::run("خصلة", &encode_png(&p.image()), &opt()).unwrap().doc; let l: Vec<_> = d.layers.iter().filter(|l| l.part.as_deref().is_some_and(|k| k.starts_with("hair_lock"))).collect(); assert!(!l.is_empty(), "{:?}", d.layers.iter().map(|l| l.name.clone()).collect::<Vec<_>>()); near(bounds(&d, l[0]), [176., 150., 235., 385.], 14.0, "الخصلة");
}

#[test]
fn layers_are_ordered_named_and_editable() {
    let _g = one(); let mut e = Engine::new(done().0.clone()); let at = |e: &Engine, k: &str| e.doc.layers.iter().position(|l| l.part.as_deref() == Some(k)).unwrap();
    assert!(at(&e, "head") < at(&e, "eye_r") && at(&e, "eye_r") < at(&e, "pupil_r"), "الترتيب من ورا لگدام"); let r = &e.doc.layers[at(&e, "reference")]; assert!(!r.visible && r.locked && r.kind == LayerKind::Image, "المرجع مخفي ومقفول");
    let mut n: Vec<_> = e.doc.layers.iter().map(|l| l.name.clone()).collect(); let c = n.len(); n.sort(); n.dedup(); assert_eq!(n.len(), c, "كل طبقة إلها اسمها");
    let id = e.doc.layers[at(&e, "hand_l")].id; e.call("live_part", &json!({"layer": id, "part": "foot_l"})).unwrap(); let l = e.doc.layer(id).unwrap(); assert_eq!((l.name.as_str(), l.group.as_deref()), ("قدم يسار", Some("الأرجل")));
    assert!(e.call("live_part", &json!({"layer": id, "part": "xyz"})).is_err()); e.call("undo", &json!({})).unwrap(); assert_eq!(e.doc.layer(id).unwrap().part.as_deref(), Some("hand_l"));
}

#[test]
fn reassembled_picture_matches_and_the_score_is_honest() {
    let _g = one(); let s = &note(&done().0)["score"]; let g = |k: &str| s[k].as_f64().unwrap(); assert!(g("delta") < 2.0 && g("color") > 0.93 && g("edges") > 0.95 && g("shape") > 0.985, "{s}");
    // نفس الصورة = كامل، وصورة غلط = رقم واطي (المقياس مو ثابت)
    let m = live::work(boy(), &opt()); let bg = Some(live::lab([250.0; 3])); let a = live::compare::score(&m.lab, &m.lab, m.w, m.h, bg); assert!(a.delta == 0.0 && a.color == 1.0 && a.edges > 0.999 && a.shape == 1.0, "{a:?}");
    let mut bad = m.lab.clone(); for y in 0..m.h { bad[y * m.w..(y + 1) * m.w].rotate_right(m.w / 5); } let b = live::compare::score(&m.lab, &bad, m.w, m.h, bg); assert!(b.color < 0.7 && b.edges < 0.5 && b.shape < 0.8, "{b:?}");
}

#[test]
fn rig_bends_only_the_limb_it_should() {
    let _g = one(); let mut e = Engine::new(done().0.clone()); let r = e.call("live_rig", &json!({})).unwrap(); assert!(r["bones"].as_u64().unwrap() >= 13, "{r}"); assert_eq!(r["loose"].as_array().unwrap().len(), 0, "{r}");
    for n in ["الرأس", "العمود", "عضد يسار", "ساعد يمين", "فخذ يسار", "ساق يمين", "قدم يسار"] { assert!(e.doc.bones.iter().any(|b| b.name == n), "ماكو عظمة {n}: {:?}", e.doc.bones.iter().map(|b| &b.name).collect::<Vec<_>>()); }
    // الوضعية الأصلية ما تتغير بالربط
    let pic = |d: &Document| risha_core::raster::rasterize(d, &risha_core::render::draw_list(d, 0.0, None), &Default::default(), 0.3, true).px; let diff = |a: &[u8], b: &[u8]| a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 40).count() as f32 / a.len() as f32;
    let before = pic(&done().0); let rest = pic(&e.doc); assert!(diff(&before, &rest) < 0.002, "{}", diff(&before, &rest));
    e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": 48})).unwrap(); assert!(!e.doc.tracks.is_empty());
    // الناقص ينذكر وما ينبني من الخيال
    let mut e = Engine::new(done().0.clone()); let j: Vec<Value> = note(&e.doc)["joints"].as_array().unwrap().iter().filter(|j| !["shoulder_l", "elbow_l", "wrist_l", "hand_l"].contains(&j["name"].as_str().unwrap())).cloned().collect();
    let r = e.call("live_rig", &json!({"joints": j})).unwrap(); assert!(r["missing"].as_array().unwrap().contains(&json!("shoulder_l"))); assert!(!e.doc.bones.iter().any(|b| b.name == "عضد يسار")); assert!(e.call("live_rig", &json!({"joints": []})).is_err());
    // إعادة التجهيز تستبدل القديم
    let n = e.doc.bones.len(); e.call("live_rig", &json!({"joints": j})).unwrap(); assert_eq!(e.doc.bones.len(), n);
    assert!(Engine::new(Document::new("x", 100, 100, 24, 1)).call("live_rig", &json!({})).is_err());
}

#[test]
fn saved_project_reopens_the_same() {
    let _g = one(); let (d, b) = done(); let (l, w) = io::decode(b).map(|l| (l.doc, l.assets)).unwrap(); assert_eq!(l.layers.len(), d.layers.len()); assert_eq!(l.meta["live_draw"], d.meta["live_draw"]); assert_eq!(serde_json::to_value(&l.layers).unwrap(), serde_json::to_value(&d.layers).unwrap()); assert_eq!(w.len(), 1);
    let o: Opt = serde_json::from_value(note(d)["options"].clone()).unwrap(); assert_eq!(o, opt().safe(), "الإعدادات تنعاد على صورة ثانية");
}

#[test]
fn it_pauses_continues_and_cancels() {
    let _g = one(); let png = encode_png(boy()); JOB.order(1); let p = png.clone(); let t = std::thread::spawn(move || live::run("x", &p, &opt()).map(|i| i.doc.layers.len())); std::thread::sleep(std::time::Duration::from_millis(400)); assert!(!t.is_finished(), "واگف"); let a = JOB.now(); std::thread::sleep(std::time::Duration::from_millis(150)); assert_eq!(a, JOB.now());
    JOB.order(0); assert!(t.join().unwrap().unwrap() > 10); JOB.start(); let t = std::thread::spawn(move || live::run("x", &png, &opt()).map(|_| ())); std::thread::sleep(std::time::Duration::from_millis(60)); JOB.order(2); assert_eq!(t.join().unwrap(), Err("cancelled".to_string())); JOB.start();
}

#[test]
fn small_figure_in_a_wide_canvas_gets_full_detail() {
    let _g = one(); let (b, w) = (boy(), 3000usize); let mut px = [250u8, 250, 250, 255].repeat(w * 1700); for y in 0..b.h as usize { let s = y * b.w as usize * 4; let t = ((y + 300) * w + 1200) * 4; px[t..t + b.w as usize * 4].copy_from_slice(&b.px[s..s + b.w as usize * 4]); }
    let d = live::run("صغير", &encode_png(&Rgba { w: w as u32, h: 1700, px }), &opt()).unwrap().doc; let n = note(&d); assert!(n["focus"].is_array(), "{n}"); part(&d, "pupil_l"); part(&d, "foot_r"); assert!(n["score"]["color"].as_f64().unwrap() > 0.92, "{n}");
}

/// صورة الولد لملفات jpg/webp الثابتة (تشغيل يدوي): cargo test … -- --ignored dump
#[test]
#[ignore]
fn dump() { std::fs::write(std::env::var("LD_OUT").unwrap(), encode_png(boy())).unwrap(); }
