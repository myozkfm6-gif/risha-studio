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

/// كاميرا خربانة: قفزات، نقاط تختفي، أرقام فاسدة وضخمة، وقت يرجع. ما يكرش، وكل عظمة تبقى رقم صحيح وقريبة من اللوحة، وبعد التسجيل ترجع مكانها.
#[test]
fn a_broken_camera_never_breaks_a_character() {
    use risha_core::{perform::{self, Raw, WriteArgs}, render};
    let mut files = vec![];
    for dir in [concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples").to_string(), std::env::var("RISHA_MORE").unwrap_or_default()] {
        if let Ok(r) = std::fs::read_dir(dir) { files.extend(r.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "risha"))); }
    }
    let mut seed = 7u32;
    let mut rnd = move || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / 16777216.0 };
    let mut done = 0;
    for f in files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let Ok(l) = risha_core::io::decode(&std::fs::read(&f).unwrap()) else { continue };
        let mut d = l.doc;
        if d.bones.is_empty() || d.bones.len() > 400 { continue }
        d.frames = d.frames.max(d.fps * 2 + 30);
        let stop = d.frames as f32 - 1.0;
        let bad = |x: f32, v: f32| if x < 0.02 { f32::NAN } else if x < 0.03 { f32::INFINITY } else if x < 0.04 { 1e20 } else { v };
        let mut samples: Vec<Raw> = vec![];
        for i in 0..40 {
            let mut r = Raw { t: i as f32 / 30.0 - if i == 20 { 0.5 } else { 0.0 }, aspect: Some(bad(rnd(), 0.75)), ..Default::default() };
            for k in ["jawOpen", "eyeBlinkLeft", "eyeBlinkRight", "eyeLookInLeft", "mouthPucker", "browInnerUp"] { r.shapes.insert(k.into(), bad(rnd(), rnd() * 2.0 - 0.5)); }
            if rnd() > 0.2 { r.head = Some((0..if rnd() < 0.05 { 3 } else { 16 }).map(|_| bad(rnd(), rnd() * 4.0 - 2.0)).collect()); }
            if rnd() > 0.2 { r.pose = Some((0..if rnd() < 0.05 { 5 } else { 33 }).map(|_| [bad(rnd(), rnd() * 3.0 - 1.0), bad(rnd(), rnd() * 3.0 - 1.0), rnd()]).collect()); }
            for _ in 0..(rnd() * 4.0) as usize { r.hands.push((0..if rnd() < 0.1 { 2 } else { 21 }).map(|_| [bad(rnd(), rnd()), bad(rnd(), rnd()), 0.0]).collect()); }
            if rnd() < 0.05 { r.t = f32::NAN; }
            samples.push(r);
        }
        let start = render::frame_ctx(&d, 0.0).world;
        let end = render::frame_ctx(&d, stop).world;
        let a = WriteArgs { samples, from: 0.0, neutral: None, body: true, only: None, gain: Some(2.0), start: None };
        if perform::write(&mut d, &a, None).is_err() { continue }
        done += 1;
        let far = (d.width + d.height) as f32 * 2.0;
        for t in (0..d.frames).step_by(3) {
            let w = render::frame_ctx(&d, t as f32).world;
            for (i, m) in w.iter().enumerate().take(start.len()) {
                assert!([m.a, m.b, m.c, m.d, m.tx, m.ty].iter().all(|v| v.is_finite()), "{name} {t}: {} {m:?}", d.bones[i].name);
                assert!((m.tx - start[i].tx).hypot(m.ty - start[i].ty) < far + (end[i].tx - start[i].tx).hypot(end[i].ty - start[i].ty), "{name} {t}: {} طارت {m:?}", d.bones[i].name);
            }
        }
        let back = render::frame_ctx(&d, stop).world;
        for (i, (m, o)) in back.iter().zip(&end).enumerate() { assert!((m.tx - o.tx).hypot(m.ty - o.ty) < 3.0, "{name}: {} ما رجعت {m:?} {o:?}", d.bones[i].name); }
    }
    assert!(done > 5, "{done}");
    println!("{done} شخصية");
}

/// كل حركة (جاهزة، كاميرا، تعبير، رقصة، دبكة...) من نص المشهد على كل شخصية: ما تكرش، والي قبلها يبقى نفسه، والتراجع يرجع كلشي.
#[test]
fn every_move_leaves_the_earlier_scene_alone() {
    use risha_core::{presets, render};
    let mut files = vec![];
    for dir in [concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples").to_string(), std::env::var("RISHA_MORE").unwrap_or_default()] {
        if let Ok(r) = std::fs::read_dir(dir) { files.extend(r.flatten().map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "risha"))); }
    }
    let pose = |i: usize| { let u = (i as f32 * 0.3).sin() * 0.1; let mut p = vec![[0.5, 0.1, 1.0]; 33]; for (k, x, y) in [(11, 0.57, 0.23), (12, 0.43, 0.23), (13, 0.65, 0.3 + u), (14, 0.35, 0.3 - u), (15, 0.7, 0.2 + u), (16, 0.3, 0.4), (23, 0.55, 0.5), (24, 0.45, 0.5), (25, 0.55, 0.7), (26, 0.45, 0.7), (27, 0.55, 0.9), (28, 0.45, 0.9)] { p[k] = [x, y, 1.0]; } p };
    let samples: Vec<_> = (0..30).map(|i| json!({"t": i as f32 / 24.0, "pose": pose(i), "aspect": 1.0, "shapes": {"jawOpen": (i % 7) as f32 / 7.0, "eyeBlinkLeft": 0.0}, "voice": [0.4, 0.5]})).collect();
    let mut calls: Vec<(String, serde_json::Value)> = presets::PRESETS.iter().map(|p| ("apply_preset".to_string(), json!({"name": p.0, "from": 50, "to": 98}))).collect();
    calls.push(("perform_write".into(), json!({"samples": samples, "from": 50, "body": true})));
    calls.push(("express".into(), json!({"name": "happy", "from": 50, "to": 98})));
    calls.push(("auto_blink".into(), json!({"from": 50, "to": 98})));
    calls.push(("dance".into(), json!({"style": "dabke", "from": 50, "to": 98})));
    calls.push(("gait".into(), json!({"kind": "walk", "from": 50, "to": 98})));
    calls.push(("look_at".into(), json!({"x": 0, "y": 0, "from": 50, "to": 98})));
    let (mut n, mut bad) = (std::collections::BTreeMap::<String, usize>::new(), vec![]);
    for f in files {
        let name = f.file_stem().unwrap().to_string_lossy().to_string();
        let Ok(l) = risha_core::io::decode(&std::fs::read(&f).unwrap()) else { continue };
        let mut d = l.doc;
        if d.bones.is_empty() || d.bones.len() > 400 { continue }
        d.frames = d.frames.max(140);
        let was: Vec<_> = (0..49).step_by(6).map(|f| render::frame_ctx(&d, f as f32).world).collect();
        let text = serde_json::to_string(&d).unwrap();
        for (m, a) in &calls {
            let mut e = Engine::new(d.clone());
            let Ok(r) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| e.call(m, a))) else { bad.push(format!("{name} {m} {}: انهيار", a["name"])); continue };
            if r.is_err() { continue }
            *n.entry(m.clone()).or_default() += 1;
            let far = was.iter().zip((0..49).step_by(6)).flat_map(|(w, f)| { let v = render::frame_ctx(&e.doc, f as f32).world; w.iter().zip(v).map(|(a, b)| (a.tx - b.tx).hypot(a.ty - b.ty)).collect::<Vec<_>>() }).fold(0.0, f32::max);
            if !(far <= 1.0) { bad.push(format!("{name} {m} {}: الي قبلها تغير {far}", a["name"])); }
            if !(50..140).step_by(9).all(|f| render::frame_ctx(&e.doc, f as f32).world.iter().all(|q| q.a.is_finite() && q.tx.is_finite() && q.ty.is_finite())) { bad.push(format!("{name} {m}: رقم فاسد")); }
            e.call("undo", &json!({})).unwrap();
            if serde_json::to_string(&e.doc).unwrap() != text { bad.push(format!("{name} {m} {}: التراجع ناقص", a["name"])); }
        }
    }
    println!("{n:?}");
    assert!(bad.is_empty(), "{}: {}", bad.len(), bad.join("\n"));
    assert!(n.values().sum::<usize>() > 100, "{n:?}");
}

/// قطعة مقصوصة بقناع (رسمة الحذاء بقالبه، الحلگ بالوجه) تبقى بيه لما الشخصية تتحرك.
#[test]
fn masked_pieces_stay_inside_their_mask() {
    use risha_core::render::{frame_ctx, layer_shapes, FrameCtx};
    let boxed = |q: &risha_core::model::Document, c: &FrameCtx, li: usize, f: u32| { let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN]; for p in layer_shapes(q, c, li, f, None).into_iter().flatten() { b = [b[0].min(p.0), b[1].min(p.1), b[2].max(p.0), b[3].max(p.1)]; } (b[0] < b[2]).then_some(b) };
    let cover = |a: [f32; 4], b: [f32; 4]| (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0) / ((a[2] - a[0]) * (a[3] - a[1])).max(1.0);
    let (mut pairs, mut bad) = (0, vec![]);
    for dir in [concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples").to_string(), std::env::var("RISHA_MORE").unwrap_or_default()] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for p in rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "risha")) {
            let d = risha_core::io::decode(&std::fs::read(&p).unwrap()).unwrap().doc;
            if d.bones.is_empty() { continue; }
            let (c0, to) = (frame_ctx(&d, 0.0), (d.frames as i64 - 1).min(47));
            for mv in ["walk_in_place", "wave", "jump"] {
                let mut e = Engine::new(d.clone());
                if e.call("apply_preset", &json!({"name": mv, "from": 0, "to": to})).is_err() { continue; }
                for (li, l) in d.layers.iter().enumerate() {
                    let Some(ci) = l.clip.and_then(|c| d.layers.iter().position(|x| x.id == c)) else { continue };
                    if l.clip_invert || !l.clip_add.is_empty() || c0.pose.layer_opacity[li] < 0.1 { continue; }
                    let (Some(a), Some(m)) = (boxed(&d, &c0, li, 0), boxed(&d, &c0, ci, 0)) else { continue };
                    let base = cover(a, m); if base < 0.3 { continue; }
                    pairs += 1;
                    for f in (0..=to).step_by(6) {
                        let c = frame_ctx(&e.doc, f as f32);
                        let (Some(a), Some(m)) = (boxed(&e.doc, &c, li, f as u32), boxed(&e.doc, &c, ci, f as u32)) else { continue };
                        if cover(a, m) < 0.45 * base { bad.push(format!("{} {mv} f{f} «{}» / «{}»", p.file_name().unwrap().to_string_lossy(), l.name, d.layers[ci].name)); break; }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{pairs}: {bad:#?}");
}

/// الوگوع والگومة يمشون بنعومة: الجسم يميل ويكمل، ما يرجع واگف بنص الحركة.
#[test]
fn a_fall_never_springs_back_up() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "risha")) {
        let Ok(l) = risha_core::io::decode(&std::fs::read(e.path()).unwrap()) else { continue };
        let mut d = l.doc;
        if d.bones.is_empty() || d.frames < 30 { continue; }
        let to = (d.frames as f32 - 1.0).min(d.fps as f32 * 2.0);
        let args = |name: &str| risha_core::presets::Args { name: name.into(), from: 0.0, to, cycle: 0.0, distance: -1.0, direction: 0.0, across: false, strength: 1.0, turn: false, ease: "linear".into(), from_edge: Default::default() };
        if risha_core::presets::apply(&mut d, &args("fall")).is_err() { continue; }
        // العظمة الي انقلبت أكثر شي هي الجذر
        let at = |f: f32| risha_core::anim::evaluate_keys(&d, f);
        let (a, b) = (at(0.0), at(to));
        let Some(i) = (0..d.bones.len()).filter(|&i| d.bones[i].parent.is_none()).max_by(|&x, &y| (b.locals[x].rot - a.locals[x].rot).abs().total_cmp(&(b.locals[y].rot - a.locals[y].rot).abs())) else { continue };
        let full = b.locals[i].rot - a.locals[i].rot;
        if full.abs() < 1.0 { continue; }
        seen += 1;
        let part: Vec<f32> = (0..=to as i32).map(|f| (at(f as f32).locals[i].rot - a.locals[i].rot) / full).collect();
        for (f, w) in part.windows(2).enumerate() { assert!((w[1] - w[0]).abs() < 0.4, "{:?}: طفرة بإطار {f}: {:?}", e.file_name(), w); }
        let down = part.iter().position(|p| *p > 0.9).unwrap();
        assert!(part[down..].iter().all(|p| *p > 0.75), "{:?}: گام بنص الوگوع {:?}", e.file_name(), part);
    }
    assert!(seen > 5, "{seen}");
}

/// بالقفزة الإيد ترتفع وتنزل على كم إطار، مو تطفر من حالة لحالة.
#[test]
fn arms_flow_during_a_jump() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples");
    let mut seen = 0;
    for e in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "risha")) {
        let Ok(l) = risha_core::io::decode(&std::fs::read(e.path()).unwrap()) else { continue };
        let mut d = l.doc;
        d.tracks.retain(|t| !matches!(t.target, risha_core::model::Target::Bone(_)));
        let to = d.fps as f32 * 2.0;
        if d.bones.is_empty() || to > d.frames as f32 - 1.0 { continue; }
        let a = risha_core::presets::Args { name: "jump".into(), from: 0.0, to, cycle: 0.0, distance: -1.0, direction: 0.0, across: false, strength: 1.0, turn: false, ease: "linear".into(), from_edge: Default::default() };
        if risha_core::presets::apply(&mut d, &a).is_err() { continue; }
        let at = |f: i32| risha_core::anim::evaluate_keys(&d, f as f32).locals.iter().map(|l| l.rot).collect::<Vec<_>>();
        let rows: Vec<Vec<f32>> = (0..=to as i32).map(at).collect();
        for i in 0..d.bones.len() {
            let (lo, hi) = rows.iter().fold((f32::MAX, f32::MIN), |m, r| (m.0.min(r[i]), m.1.max(r[i])));
            if hi - lo < 0.6 { continue; }
            seen += 1;
            for (f, w) in rows.windows(2).enumerate() { assert!((w[1][i] - w[0][i]).abs() < 0.55 * (hi - lo), "{:?} {} إطار {f}: {} ← {}", e.file_name(), d.bones[i].name, w[0][i], w[1][i]); }
        }
    }
    assert!(seen > 5, "{seen}");
}
