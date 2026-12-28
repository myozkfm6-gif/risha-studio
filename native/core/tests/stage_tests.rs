//! المسرح: العمق، حركات الكاميرا، المسك، الجمهور، الحوار، والترجمة.
use risha_core::fx::Fx;
use risha_core::render;
use risha_core::model::*;
use risha_core::{anim, rig, Engine};
use serde_json::json;
use std::f32::consts::PI;

fn bone(d: &mut Document, name: &str, parent: Option<Id>, x: f32, y: f32, rot: f32, len: f32) -> Id {
    let id = d.alloc();
    d.bones.push(Bone { id, name: name.into(), parent, x, y, rot, sx: 1.0, sy: 1.0, length: len, color: 0, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: None, owner: None });
    id
}
fn draw(d: &mut Document, b: Id, pts: &[(f32, f32)]) {
    let (l, s) = (d.alloc(), d.alloc());
    let points: Vec<_> = pts.iter().map(|p| json!({"x": p.0, "y": p.1, "p": 1.0})).collect();
    let l: Layer = serde_json::from_value(json!({"id": l, "name": format!("l{l}"), "kind": "draw", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal", "bone": b,
        "cells": [{"frame": 0, "strokes": [{"id": s, "color": 0xFF333333u32, "width": 8.0, "brush": "ink", "opacity": 1.0, "points": points}]}]})).unwrap();
    d.layers.push(l);
}
/// إنسان جنبي بمكان x.
fn man(d: &mut Document, x: f32) -> Id {
    let root = bone(d, "root", None, x, 300.0, 0.0, 10.0);
    let body = bone(d, "body", Some(root), 0.0, 0.0, -PI / 2.0, 110.0);
    let head = bone(d, "head", Some(body), 120.0, 0.0, 0.0, 60.0);
    draw(d, body, &[(x - 20.0, 300.0), (x - 20.0, 190.0), (x + 20.0, 190.0), (x + 20.0, 300.0)]);
    draw(d, head, &[(x, 180.0), (x, 120.0)]);
    for (s, o) in [("l", -18.0f32), ("r", 18.0)] {
        let th = bone(d, &format!("leg_{s}"), Some(root), o, 0.0, PI / 2.0 - 0.05 * o.signum(), 80.0);
        let sh = bone(d, &format!("shin_{s}"), Some(th), 80.0, 0.0, 0.1 * o.signum(), 80.0);
        let ar = bone(d, &format!("arm_{s}"), Some(body), 100.0, o * 1.4, PI - 0.15 * o.signum(), 60.0);
        let fo = bone(d, &format!("forearm_{s}"), Some(ar), 60.0, 0.0, 0.0, 55.0);
        draw(d, th, &[(x + o, 300.0), (x + o, 380.0)]); draw(d, sh, &[(x + o, 380.0), (x + o, 458.0)]);
        draw(d, ar, &[(x + o * 1.4, 200.0), (x + o * 1.7, 260.0)]); draw(d, fo, &[(x + o * 1.7, 260.0), (x + o * 1.9, 315.0)]);
    }
    root
}
fn tip(d: &Document, f: f32, b: Id) -> (f32, f32) { let i = d.bone_index(b).unwrap(); rig::world(d, &anim::evaluate(d, f).locals)[i].apply(d.bones[i].length, 0.0) }
fn id(d: &Document, n: &str, k: usize) -> Id { d.bones.iter().filter(|b| b.name == n).nth(k).unwrap().id }
fn engine(d: Document) -> Engine { Engine::from_bytes(&risha_core::io::encode(&d, &Default::default(), "t").unwrap()).unwrap().0 }

/// صندوق مرسوم بدون عظام.
fn block(d: &mut Document, name: &str, b: [f32; 4]) -> Id {
    let (l, s) = (d.alloc(), d.alloc());
    let points: Vec<_> = [(b[0], b[1]), (b[2], b[1]), (b[2], b[3]), (b[0], b[3])].iter().map(|p| json!({"x": p.0, "y": p.1, "p": 1.0})).collect();
    let l2: Layer = serde_json::from_value(json!({"id": l, "name": name, "kind": "draw", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal", "bone": null,
        "cells": [{"frame": 0, "strokes": [{"id": s, "color": 0xFF333333u32, "width": 2.0, "brush": "ink", "opacity": 1.0, "points": points, "fill": 0xFF3377AAu32, "closed": true}]}]})).unwrap();
    d.layers.push(l2);
    l
}
fn at(d: &Document, l: Id, f: f32) -> (f32, f32) {
    let c = render::frame_ctx(d, f); let i = d.layer_index(l).unwrap();
    let p: Vec<(f32, f32)> = render::layer_shapes(d, &c, i, f as u32, None).into_iter().flatten().collect();
    (p.iter().map(|q| q.0).sum::<f32>() / p.len() as f32, p.iter().map(|q| q.1).sum::<f32>() / p.len() as f32)
}

#[test]
fn depth_keeps_the_still_picture_and_separates_layers_when_the_camera_moves() {
    let mut d = Document::new("d", 1000, 500, 24, 60);
    d.layers.clear();
    let sky = block(&mut d, "sky", [-10.0, -10.0, 1010.0, 510.0]);
    let hill = block(&mut d, "hill", [600.0, 200.0, 800.0, 330.0]);
    let floor = block(&mut d, "floor", [-10.0, 380.0, 1010.0, 510.0]);
    man(&mut d, 400.0);
    let bush = block(&mut d, "bush", [50.0, 440.0, 200.0, 520.0]);
    let before = render::draw_list(&d, 0.0, None);
    let mut e = engine(d);
    let v = e.call("auto_depth", &json!({"frame": 0})).unwrap();
    let z = |l: Id| v.as_array().unwrap().iter().find(|x| x[0] == l).unwrap()[1].as_f64().unwrap();
    assert!(z(sky) == 0.0 && z(hill) > 0.0 && z(hill) < z(floor) && z(floor) == 1.0 && z(bush) > 1.0, "{v}");
    assert_eq!(before, render::draw_list(&e.doc, 0.0, None), "الكاميرا الواگفة ما تغير ولا بكسل");
    for m in risha_core::stage::MOVES { 
        e.call("camera_shot", &json!({"kind": m.0, "from": 0, "to": 48})).unwrap_or_else(|x| panic!("{}: {x}", m.0));
        for f in 0..=48 {
            let p = anim::evaluate(&e.doc, f as f32); let c = p.camera;
            let fo = risha_core::fx::focal(&e.doc); let k = c[2] * fo / (fo - p.camera_z);
            let (rx, ry) = (500.0 * (1.0 - 1.0 / k), 250.0 * (1.0 - 1.0 / k));
            assert!(c[2] >= 0.999 && c[0].abs() <= rx + 6.0 && c[1].abs() <= ry + 6.0, "{} إطار {f}: حافة اللوحة تبين {c:?}", m.0);
        }
    }
    e.call("undo", &json!({})).unwrap();
}

#[test]
fn held_thing_stays_in_the_palm_then_falls_to_the_floor() {
    for whole in [false, true] {
        let mut d = Document::new("h", 1000, 500, 24, 72);
        d.layers.clear();
        man(&mut d, 300.0);
        let cup = block(&mut d, "cup", [350.0, 300.0, 370.0, 320.0]);
        let (ar, fo) = (id(&d, "arm_r", 0), id(&d, "forearm_r", 0));
        d.tracks.push(Track { target: Target::Bone(ar), channel: Channel::Rot, keys: vec![Key { frame: 24.0, value: d.bone(ar).unwrap().rot, interp: Interp::Ease }, Key { frame: 40.0, value: d.bone(ar).unwrap().rot - 1.2, interp: Interp::Ease }] });
        let from = if whole { 0 } else { 12 };
        let was = at(&d, cup, 0.0);
        let mut e = engine(d);
        let mut a = json!({"layer": cup, "hand": "r", "from": from});
        if !whole { a["to"] = json!(44); a["after"] = json!("drop"); }
        let r = e.call("hold", &a).unwrap();
        if !whole { assert!(r["reach"] == true, "{r}"); let p = at(&e.doc, cup, 6.0); assert!((p.0 - was.0).hypot(p.1 - was.1) < 0.6, "قبل المسك بمكانه"); }
        let mut off = vec![];
        for f in (from + 6)..=44 { let (p, h) = (at(&e.doc, cup, f as f32), tip(&e.doc, f as f32, fo)); let d = (p.0 - h.0).hypot(p.1 - h.1); off.push(d); assert!(d < 8.0, "{whole} إطار {f}: طلع من الكف {p:?} {h:?}"); }
        assert!(off.iter().cloned().fold(0.0, f32::max) - off.iter().cloned().fold(9.0, f32::min) < 1.0, "ثابتة بالكف {off:?}");
        if !whole {
            let n = e.doc.frames as f32 - 1.0; let p = at(&e.doc, cup, n);
            assert!(p.1 > 440.0 && p.1 < 465.0, "على الأرض {p:?}");
        }
        assert!(e.call("hold", &a).is_err(), "مربوطة مرتين");
    }
}

#[test]
fn box_is_carried_between_both_hands_and_follows_the_body() {
    let mut d = Document::new("h", 1000, 500, 24, 48);
    d.layers.clear();
    man(&mut d, 300.0);
    let cup = block(&mut d, "box", [600.0, 400.0, 640.0, 430.0]);
    let (fl, fr) = (id(&d, "forearm_l", 0), id(&d, "forearm_r", 0));
    let root = d.bones.iter().position(|b| b.parent.is_none()).unwrap();
    let (rid, x0) = (d.bones[root].id, d.bones[root].x);
    d.tracks.push(Track { target: Target::Bone(rid), channel: Channel::X, keys: vec![Key { frame: 0.0, value: x0, interp: Interp::Linear }, Key { frame: 47.0, value: x0 + 200.0, interp: Interp::Linear }] });
    let mut e = engine(d);
    let r = e.call("hold", &json!({"layer": cup, "hand": "both"})).unwrap();
    assert_eq!(r["hand"], "both");
    let first = at(&e.doc, cup, 0.0);
    for f in [0, 12, 24, 47] {
        let (p, a, b) = (at(&e.doc, cup, f as f32), tip(&e.doc, f as f32, fl), tip(&e.doc, f as f32, fr));
        let mid = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        assert!((p.0 - mid.0).hypot(p.1 - mid.1) < 20.0, "إطار {f}: الصندوق مو بين الإيدين {p:?} {a:?} {b:?}");
    }
    let last = at(&e.doc, cup, 47.0);
    assert!((last.0 - first.0 - 200.0).abs() < 6.0, "ما مشى ويا الجسم {first:?} {last:?}");
}

#[test]
fn crowd_is_behind_smaller_and_wears_other_colours() {
    let mut d = Document::new("c", 1000, 500, 24, 48);
    d.layers.clear();
    man(&mut d, 500.0);
    let mine: Vec<Id> = d.layers.iter().map(|l| l.id).collect();
    let mut e = engine(d);
    let r = e.call("crowd", &json!({"count": 8, "act": "groove"})).unwrap();
    assert_eq!(r["count"], 8);
    assert_eq!(e.doc.layers.len(), mine.len() * 9);
    assert_eq!(e.doc.layers.iter().rev().take(mine.len()).map(|l| l.id).rev().collect::<Vec<_>>(), mine, "الأصلي گدام الكل");
    assert_eq!(e.doc.frames, 48);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.layers.len(), mine.len());
    let skin = 0xFFE0A080u32; let shirt = 0xFF2050E0u32;
    assert_eq!(risha_core::stage::recolor(skin, 0.5, 0.8), skin, "البشرة ما تتغير");
    assert_ne!(risha_core::stage::recolor(shirt, 0.5, 0.8), shirt);
}

#[test]
fn subtitles_light_one_word_at_a_time_and_ignore_the_camera() {
    let mut d = Document::new("s", 1000, 500, 24, 96);
    d.layers.clear();
    man(&mut d, 500.0);
    let mut e = engine(d);
    let l = e.call("subtitles", &json!({"lines": [{"text": "هلا بيك شلونك اليوم يا صديقي العزيز", "from": 0, "to": 48}]})).unwrap()["layer"].as_u64().unwrap();
    let cells = &e.doc.layer(l).unwrap().cells;
    let words = cells.iter().filter(|c| !c.strokes.is_empty()).count();
    assert_eq!(words, 7);
    for c in cells.iter().filter(|c| !c.strokes.is_empty()) {
        assert!(c.strokes.iter().any(|s| s.fill == Some(0xFFFFD23F)), "كلمة مضوية");
        assert!(c.strokes.iter().flat_map(|s| s.points.iter()).all(|p| p.x > 0.0 && p.x < 1000.0 && p.y < 500.0));
    }
    assert!(cells.last().unwrap().strokes.is_empty(), "تختفي بعد الكلام");
    let show = |e: &Engine| { let v = render::draw_list(&e.doc, 10.0, None); let n = v.len(); v[n - 200..].to_vec() };
    let a = show(&e);
    e.call("camera_shot", &json!({"kind": "push", "from": 0, "to": 48})).unwrap();
    assert_eq!(a, show(&e), "ثابتة على الشاشة");
    // مرة ثانية تعوض القديمة
    e.call("subtitles", &json!({"lines": [{"text": "hello world", "from": 0, "to": 20}]})).unwrap();
    assert_eq!(e.doc.layers.iter().filter(|l| l.name == "ترجمة").count(), 1);
}

#[test]
fn talk_moves_the_camera_to_whoever_speaks() {
    let mut d = Document::new("t", 1000, 500, 24, 24);
    d.layers.clear();
    man(&mut d, 250.0); man(&mut d, 750.0);
    let mut e = engine(d);
    let all = e.call("characters", &json!({})).unwrap();
    let x = |k: usize| { let b = &all[k]["bounds"]; (b[0].as_f64().unwrap() + b[2].as_f64().unwrap()) / 2.0 };
    let r = e.call("talk", &json!({"lines": [{"who": 1, "text": "شلونك اليوم"}, {"who": 2, "text": "زين الحمد لله"}], "subtitles": true})).unwrap();
    for k in 0..2 {
        let f = (r["spans"][k][0].as_f64().unwrap() + r["spans"][k][1].as_f64().unwrap()) / 2.0;
        let c = anim::evaluate(&e.doc, f as f32).camera;
        assert!(c[2] > 1.3 && ((c[0] as f64 + 500.0) - x(k)).abs() < 160.0, "الجملة {k}: {c:?} والمتكلم {}", x(k));
    }
    assert!(e.doc.frames as u64 > r["to"].as_u64().unwrap());
}

#[test]
fn every_sound_is_audible_ends_silent_and_never_clips() {
    let mut seen = std::collections::HashSet::new();
    for (id, name, _) in risha_core::sfx::SOUNDS {
        assert!(seen.insert(*id));
        let s = risha_core::sfx::sound(id, 1).unwrap_or_else(|| panic!("{name} بدون صوت"));
        let rms = (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        assert!(s.iter().all(|x| x.is_finite() && x.abs() <= 0.9) && rms > 0.01, "{name} {rms}");
        assert!(s.last().unwrap().abs() < 0.02, "{name} طقة بالنهاية");
        assert!(s.iter().sum::<f32>().abs() / (s.len() as f32) < 0.12, "{name} منحرف");
    }
    assert!(risha_core::sfx::sound("nope", 1).is_none());
}

#[test]
fn footsteps_land_when_the_foot_lands() {
    let mut d = Document::new("f", 1200, 500, 24, 60);
    d.layers.clear();
    man(&mut d, 200.0);
    let mut e = engine(d);
    assert!(e.call("add_steps", &json!({})).is_err(), "واگف: ماكو خطوات");
    let g = e.call("gait", &json!({"kind": "walk", "from": 0, "to": 59})).unwrap();
    let cycle = g["cycle"].as_f64().unwrap();
    let r = e.call("add_steps", &json!({"surface": "step_grass"})).unwrap();
    let n = r["steps"].as_u64().unwrap() as f64;
    let want = 59.0 / cycle * 2.0;
    assert!((n - want).abs() <= 2.0, "{n} خطوة، المتوقع {want}");
    let f: Vec<f64> = r["frames"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    for w in f.windows(2) { assert!((w[1] - w[0] - cycle / 2.0).abs() < 2.5, "منتظمة {f:?} دورة {cycle}"); }
    assert_eq!(e.doc.audio.len(), 1);
    assert_eq!(e.doc.assets.len(), 1);
    e.call("add_sound", &json!({"sound": "bell", "start": 10})).unwrap();
    assert_eq!(e.doc.audio[1].start, 10.0);
    e.call("undo", &json!({})).unwrap();
    assert_eq!(e.doc.audio.len(), 1);
}

#[test]
fn dyeing_a_shirt_keeps_its_shadows_and_the_outfit_comes_back() {
    let mut d = Document::new("w", 1000, 500, 24, 24);
    d.layers.clear();
    let root = man(&mut d, 500.0);
    let (a, b, c) = (block(&mut d, "shirt", [470.0, 200.0, 530.0, 300.0]), block(&mut d, "shadow", [470.0, 280.0, 530.0, 300.0]), block(&mut d, "skin", [490.0, 120.0, 510.0, 150.0]));
    for (l, col) in [(a, 0xFF2050E0u32), (b, 0xFF1A41B6), (c, 0xFFE0A080)] { let l = d.layers.iter_mut().find(|x| x.id == l).unwrap(); l.bone = Some(root); l.cells[0].strokes[0].fill = Some(col); }
    let mut e = engine(d);
    let fill = |e: &Engine, l: Id| e.doc.layer(l).unwrap().cells[0].strokes[0].fill.unwrap();
    let p = e.call("palette", &json!({})).unwrap();
    assert_eq!(p[0]["color"], 0xFF2050E0u32); assert_eq!(p[0]["shades"], 2);
    e.call("outfit_save", &json!({"name": "أزرق"})).unwrap();
    e.call("swap_color", &json!({"from": 0xFF2050E0u32, "to": 0xFFE02020u32})).unwrap();
    assert_eq!(fill(&e, a), 0xFFE02020);
    let s = fill(&e, b); assert!((s >> 16 & 255) > 160 && (s >> 16 & 255) < 215 && (s & 255) < 60, "الظل أحمر أغمق {s:x}");
    assert_eq!(fill(&e, c), 0xFFE0A080, "البشرة ما تنمس");
    e.call("outfit_wear", &json!({"index": 0})).unwrap();
    assert_eq!((fill(&e, a), fill(&e, b)), (0xFF2050E0, 0xFF1A41B6));
}

/// المخزن: كل شخصية تطلع لوحدها بعظامها وحركتها، وشكلها بالمشهد ما يتغير، وترجع تنضاف لمشهد ثاني.
#[test]
fn character_leaves_scene_alone() {
    let read = |n: &str| std::fs::read(format!("{}/../../app/src/main/assets/examples/{n}", env!("CARGO_MANIFEST_DIR"))).ok();
    let (Some(a), Some(b)) = (read("set_moho_tony.risha"), read("set_moho_milo.risha")) else { return };
    let mut e = Engine::from_bytes(&a).unwrap().0;
    e.add_character(&b).unwrap();
    let total = e.doc.layers.len();
    let mut sum = 0;
    for who in ["1", "2"] {
        let mut c = Engine::from_bytes(&e.save_bytes().unwrap()).unwrap().0;
        let r = c.call("keep_character", &serde_json::json!({"who": who, "name": "بطلي"})).unwrap();
        assert_eq!(c.doc.name, "بطلي");
        assert!(r["bones"].as_u64().unwrap() > 20, "{r}");
        sum += c.doc.layers.len();
        assert_eq!(risha_core::cast::actors(&c.doc).len(), 0, "شخصية وحدة");
        let bytes = c.save_bytes().unwrap();
        let mut back = Engine::from_bytes(&a).unwrap().0;
        back.add_character(&bytes).unwrap();
        assert_eq!(risha_core::cast::actors(&back.doc).len(), 2);
    }
    assert!(sum <= total && sum > total / 2, "{sum} من {total}");
}

/// العرضي يصير طولي: النافذة تبقى داخل اللوحة والشخصية بنصها.
#[test]
fn reframe_follows() {
    let Ok(a) = std::fs::read(format!("{}/../../app/src/main/assets/examples/set_moho_tony.risha", env!("CARGO_MANIFEST_DIR"))) else { return };
    let e = Engine::from_bytes(&a).unwrap().0;
    let p = risha_core::stage::reframe(&e.doc, 9.0, 16.0, None);
    assert_eq!(p.len(), e.doc.frames as usize);
    let b = risha_core::presets::char_bounds(&e.doc, 0.0).unwrap();
    assert!((p[0][0] - (b[0] + b[2]) * 0.5).abs() < 40.0, "{:?} {b:?}", p[0]);
    let half = e.doc.height as f32 * 9.0 / 16.0 * 0.5;
    assert!(p.iter().all(|c| c[0] >= half - 0.5 && c[0] <= e.doc.width as f32 - half + 0.5));
}

/// شخصين قدام الكاميرا: كل واحد يحرك شخصيته بس، والشعر يتهز بالمعاينة نفسها، والكتابة للاثنين.
#[test]
fn two_people_drive_two_characters_and_hair_swings_live() {
    let mut d = Document::new("ثنائي", 900, 500, 24, 48);
    d.layers.clear();
    man(&mut d, 200.0); man(&mut d, 650.0);
    let heads = [id(&d, "head", 0), id(&d, "head", 1)];
    let hair = bone(&mut d, "hair", Some(heads[0]), 60.0, 0.0, PI * 0.9, 50.0);
    draw(&mut d, hair, &[(200.0, 120.0), (190.0, 170.0)]);
    d.fx.push(Fx::Spring { id: 0, bone: hair, stiffness: 0.12, damping: 0.12, gravity: 0.0, wind: 0.0, influence: 1.0, collide: false });
    let mut e = engine(d);
    let roll = |r: f32| vec![r.cos(), r.sin(), 0.0, 0.0, -r.sin(), r.cos(), 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -60.0, 1.0];
    let raw = |t: f32, r: f32| json!({"t": t, "shapes": {"jawOpen": 0.0}, "head": roll(r)});
    assert!(e.call("perform_start", &json!({"who": "2", "slot": 1})).is_err());
    e.call("perform_start", &json!({"who": "1", "slot": 0})).unwrap();
    e.call("perform_start", &json!({"who": "2", "slot": 1})).unwrap();
    let rot = |e: &Engine, b: Id| anim::evaluate(&e.doc, 0.0).locals[e.doc.bone_index(b).unwrap()].rot;
    let rest = [rot(&e, heads[0]), rot(&e, heads[1])];
    let mut feed = |e: &mut Engine, t: f32, a: f32, b: f32, n: bool| for (s, r) in [(0, a), (1, b)] { let mut x = raw(t, r); x["slot"] = json!(s); x["neutral"] = json!(n); e.call("perform_frame", &x).unwrap(); };
    feed(&mut e, 0.0, 0.0, 0.0, true);
    for i in 1..20 { feed(&mut e, i as f32 / 30.0, 0.0, 0.0, false); rot(&e, hair); }
    let calm = rot(&e, hair);
    let mut swing: f32 = 0.0;
    for i in 20..50 { feed(&mut e, i as f32 / 30.0, 0.4, 0.0, false); swing = swing.max((rot(&e, hair) - calm).abs()); }
    assert!((rot(&e, heads[0]) - rest[0]).abs() > 0.2 && (rot(&e, heads[1]) - rest[1]).abs() < 0.02, "كل واحد شخصيته");
    // نفس الأداء مكتوب على الخط الزمني: المعاينة لازم تهز الشعر بنفس القوة تقريباً
    let same: Vec<_> = (0..50).map(|i| raw(i as f32 / 30.0, if i >= 20 { 0.4 } else { 0.0 })).collect();
    let mut w = engine(e.doc.clone());
    w.call("perform_write", &json!({"who": "1", "samples": same, "from": 0, "neutral": raw(0.0, 0.0)})).unwrap();
    let hi = w.doc.bone_index(hair).unwrap();
    let wrote = (12..40).map(|f| (anim::evaluate(&w.doc, f as f32).locals[hi].rot - w.doc.bones[hi].rot).abs()).fold(0.0, f32::max);
    assert!(wrote > 0.02 && (swing / wrote - 1.0).abs() < 0.35, "المعاينة {swing} والمكتوب {wrote}");
    for i in 50..260 { feed(&mut e, i as f32 / 30.0, 0.4, 0.4, false); rot(&e, hair); }
    assert!((rot(&e, hair) - calm).abs() < 0.03, "الشعر يهدأ");
    assert!((rot(&e, heads[1]) - rest[1]).abs() > 0.2);
    e.call("perform_glide", &json!({"u": 1.0, "t": 9.0})).unwrap();
    assert!((rot(&e, heads[0]) - rest[0]).abs() > 0.2, "النقلة تحفظ الاثنين");
    let keys = e.doc.tracks.len();
    let s = |r: f32| (0..40).map(|i| raw(i as f32 / 20.0, if i > 12 { r } else { 0.0 })).collect::<Vec<_>>();
    for (w, r) in [("1", 0.4), ("2", -0.4)] { e.call("perform_write", &json!({"who": w, "samples": s(r), "from": 0, "neutral": raw(0.0, 0.0)})).unwrap(); }
    assert!(e.doc.live.is_none() && e.doc.tracks.len() > keys);
    let at = |b: Id| anim::evaluate_keys(&e.doc, 35.0).locals[e.doc.bone_index(b).unwrap()].rot;
    assert!((at(heads[0]) - rest[0]) * (at(heads[1]) - rest[1]) < -0.02, "عكس بعض");
}

/// الفم بقرص يلمس الأسنان واللحية هم: لازم ينقاس من الشفايف، وإلا يبقى مسكّر وأنت تحچي.
#[test]
fn moho_mouth_dials_measure_the_lips() {
    for n in ["set_moho_tony", "moho_officer"] {
        let Ok(b) = std::fs::read(format!("{}/../../app/src/main/assets/examples/{n}.risha", env!("CARGO_MANIFEST_DIR"))) else { continue };
        let f = risha_core::face::read(&Engine::from_bytes(&b).unwrap().0.doc, 0.0);
        let l = &f.mouths[0];
        assert!(l.iter().any(|x| x.1.open > 0.9) && l.iter().any(|x| x.1.open < 0.1) && l.iter().any(|x| x.1.wide > 0.9), "{n}");
    }
}
