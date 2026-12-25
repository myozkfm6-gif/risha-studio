//! الهوا والاصطدام، الرقص على الإيقاع، نقل الحركة، المشاهد الثنائية، ومشي الحيوانات.
use risha_core::fx::Fx;
use risha_core::model::*;
use risha_core::{anim, gait, rig, Engine};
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

#[test]
fn scene_wind_bends_springs_and_passes_like_a_wave() {
    let mut d = Document::new("w", 1000, 500, 24, 96);
    let trees: Vec<Id> = (0..3).map(|i| bone(&mut d, "tree", None, 100.0 + i as f32 * 400.0, 400.0, -PI / 2.0, 100.0)).collect();
    for &t in &trees { d.fx.push(Fx::Spring { id: 0, bone: t, stiffness: 0.2, damping: 0.2, gravity: 0.0, wind: 0.0, influence: 1.0, collide: false }); }
    let still: Vec<f32> = trees.iter().map(|&t| tip(&d, 40.0, t).0).collect();
    d.fx.push(Fx::Wind { id: 9, angle: 0.0, force: 1.5, gust: 0.8, range: [0.0; 2] });
    let at = |f: f32| -> Vec<f32> { trees.iter().zip(&still).map(|(&t, s)| tip(&d, f, t).0 - s).collect() };
    let lean = at(0.0);
    assert!(lean.iter().all(|x| *x > 3.0), "مايلة من أول إطار {lean:?}");
    let v: Vec<Vec<f32>> = (0..96).map(|f| at(f as f32)).collect();
    assert!((0..96).any(|f| (v[f][0] - v[f][2]).abs() > 4.0), "كل شجرة بوقتها");
    for w in v.windows(2) { assert!((w[1][0] - w[0][0]).abs() < 12.0, "بدون نطات"); }
}

#[test]
fn skirt_is_pushed_by_the_knee_and_never_crosses_the_leg() {
    let mut d = Document::new("s", 600, 500, 24, 48);
    let hip = bone(&mut d, "root", None, 300.0, 200.0, 0.0, 10.0);
    let leg = bone(&mut d, "leg_r", Some(hip), 0.0, 0.0, PI / 2.0, 160.0);
    let cloth = bone(&mut d, "skirt", Some(hip), 30.0, 0.0, PI / 2.0, 110.0);
    for (f, v) in [(0.0, PI / 2.0), (8.0, 0.4), (30.0, 0.4)] {
        let k = Key { frame: f, value: v, interp: Interp::Linear };
        match d.tracks.first_mut() { Some(t) => t.keys.push(k), None => d.tracks.push(Track { target: Target::Bone(leg), channel: Channel::Rot, keys: vec![k] }) }
    }
    let mut run = |collide: bool| { d.fx = vec![Fx::Spring { id: 0, bone: cloth, stiffness: 0.1, damping: 0.2, gravity: 1.0, wind: 0.0, influence: 1.0, collide }]; tip(&d, 28.0, cloth) };
    let (free, hit) = (run(false), run(true));
    assert!(free.0 < 345.0, "بدون اصطدام الثوب يبقى نازل {free:?}");
    assert!(hit.0 > free.0 + 30.0, "الركبة تدفعه {hit:?}");
    // فوق خط الرجل المرفوعة
    let a = 0.4f32; let s = (hit.0 - 300.0) * a.sin() - (hit.1 - 200.0) * a.cos();
    assert!(s > 0.0, "عبر الرجل {s}");
}

#[test]
fn beats_are_found_in_a_drum_track() {
    let rate = 22050u32;
    let (n, step, off) = (rate as usize * 12, 60.0 / 96.0, 0.31);
    let mut pcm = vec![0.0f32; n];
    let mut t = off;
    while t < 12.0 { let s = (t * rate as f32) as usize; for i in 0..2500 { if s + i < n { let u = i as f32 / rate as f32; pcm[s + i] += (u * 2.0 * PI * 70.0).sin() * (-u * 35.0).exp() * 0.8; } } t += step; }
    for (i, x) in pcm.iter_mut().enumerate() { *x += ((i as f32 * 0.31).sin() * 0.02) + ((i * 7919) % 101) as f32 / 101.0 * 0.01; }
    let b = risha_core::acting::beats(&pcm, rate).unwrap();
    assert!((b.bpm - 96.0).abs() < 1.5, "{}", b.bpm);
    for t in b.times.iter().filter(|t| **t > 0.3 && **t < 11.5) { let k = ((t - off) / step).round(); assert!((t - off - k * step).abs() < 0.045, "ضربة {t}"); }
    assert!(risha_core::acting::beats(&vec![0.0; n], rate).is_none(), "الصمت ما بيه إيقاع");
}

#[test]
fn dance_keeps_feet_on_the_floor_and_repeats_on_the_beat() {
    let mut d = Document::new("d", 900, 520, 24, 97); man(&mut d, 450.0);
    for (st, _) in risha_core::acting::DANCES {
        let mut e = engine(d.clone());
        e.call("dance", &json!({"style": st, "from": 0, "to": 96, "bpm": 120})).unwrap();
        let (l, r, b) = (id(&e.doc, "shin_l", 0), id(&e.doc, "shin_r", 0), id(&e.doc, "arm_l", 0));
        let y0 = tip(&d, 0.0, l).1;
        let mut arms = (f32::MAX, f32::MIN);
        for f in 0..97 { let y = tip(&e.doc, f as f32, l).1.max(tip(&e.doc, f as f32, r).1); assert!((y - y0).abs() < 6.0, "{st} إطار {f}: القدم {y} والأرض {y0}"); let a = tip(&e.doc, f as f32, b).1; arms = (arms.0.min(a), arms.1.max(a)); }
        assert!(arms.1 - arms.0 > 8.0, "{st}: الإيد تتحرك");
        e.call("undo", &json!({})).unwrap();
        assert!(e.doc.tracks.is_empty(), "تراجع بخطوة وحدة");
    }
    assert!(engine(d).call("dance", &json!({"style": "x", "from": 0, "to": 40})).is_err());
}

#[test]
fn motion_moves_to_a_character_of_another_size() {
    let mut d = Document::new("m", 900, 520, 24, 49); man(&mut d, 300.0);
    let mut e = engine(d.clone());
    e.call("dance", &json!({"style": "side", "from": 0, "to": 48, "bpm": 120})).unwrap();
    let m = e.call("motion_copy", &json!({})).unwrap();
    // نفس الشخصية بنص الحجم وبمشروع ثاني بسرعة ثانية
    let mut s = d.clone(); s.fps = 12; s.frames = 25;
    for b in s.bones.iter_mut() { b.x *= 0.5; b.y *= 0.5; b.length *= 0.5; }
    for q in s.layers.iter_mut().flat_map(|l| l.cells.iter_mut()).flat_map(|c| c.strokes.iter_mut()) { q.width *= 0.5; for p in q.points.iter_mut() { p.x *= 0.5; p.y *= 0.5; } }
    let mut t = engine(s.clone());
    t.call("motion_paste", &json!({"motion": m, "from": 0})).unwrap();
    let (a, b) = (id(&d, "shin_r", 0), id(&d, "forearm_l", 0));
    for f in 0..20 {
        let k = f as f32;
        for x in [a, b] {
            let (p, q) = (tip(&e.doc, k * 2.0, x), tip(&t.doc, k, x)); let (p0, q0) = (tip(&d, 0.0, x), tip(&s, 0.0, x));
            let (u, v) = (((p.0 - p0.0) * 0.5, (p.1 - p0.1) * 0.5), (q.0 - q0.0, q.1 - q0.1));
            assert!((u.0 - v.0).hypot(u.1 - v.1) < 4.0, "إطار {f}: {u:?} {v:?}");
        }
    }
}

#[test]
fn two_characters_touch_without_passing_through() {
    let mut d = Document::new("m", 900, 520, 24, 24); man(&mut d, 250.0); man(&mut d, 650.0);
    for k in ["handshake", "highfive", "hug", "push"] {
        let mut e = engine(d.clone());
        let r = e.call("meet", &json!({"kind": k, "a": "1", "b": "2", "from": 0})).unwrap();
        let to = r["to"].as_u64().unwrap() as f32;
        assert!(r["gap"].as_f64().unwrap() < 6.0, "{k}: {r}");
        let (h1, h2) = (id(&e.doc, "forearm_r", 0), id(&e.doc, "forearm_l", 1));
        let near = (0..=to as i32).map(|f| { let (a, b) = (tip(&e.doc, f as f32, h1), tip(&e.doc, f as f32, h2)); (a.0 - b.0).hypot(a.1 - b.1) }).fold(f32::MAX, f32::min);
        if k == "handshake" || k == "highfive" { assert!(near < 6.0, "{k}: الكفين بينهم {near}"); }
        if k == "push" {
            let v = id(&e.doc, "body", 1); let x0 = tip(&d, 0.0, v).0;
            assert!(tip(&e.doc, to, v).0 > x0 + 40.0, "المدفوع يرجع لورا");
        }
        // ما يعبر واحد من الثاني
        let (b1, b2) = (id(&e.doc, "root", 0), id(&e.doc, "root", 1));
        for f in 0..=to as i32 { assert!(tip(&e.doc, f as f32, b2).0 - tip(&e.doc, f as f32, b1).0 > 20.0, "{k} إطار {f}"); }
        e.call("undo", &json!({})).unwrap();
    }
    assert!(engine(d).call("meet", &json!({"kind": "hug", "a": "1", "b": "1", "from": 0})).is_err());
}

/// حيوان بـn رجل، أسماء العظام بدون معنى.
fn beast(pairs: usize) -> Document {
    let mut d = Document::new("a", 1600, 600, 24, 73);
    let root = bone(&mut d, "B1", None, 300.0, 300.0, 0.0, 200.0);
    draw(&mut d, root, &[(200.0, 300.0), (520.0, 300.0)]);
    let head = bone(&mut d, "head", Some(root), 240.0, -20.0, -0.6, 70.0);
    draw(&mut d, head, &[(540.0, 280.0), (600.0, 240.0)]);
    for p in 0..pairs { for s in 0..2 {
        let x = p as f32 * 200.0 / (pairs - 1).max(1) as f32 + s as f32 * 12.0;
        let a = bone(&mut d, &format!("q{p}{s}"), Some(root), x, 0.0, PI / 2.0 + 0.15, 75.0);
        let b = bone(&mut d, &format!("w{p}{s}"), Some(a), 75.0, 0.0, -0.3, 75.0);
        draw(&mut d, a, &[(300.0 + x, 300.0), (290.0 + x, 374.0)]); draw(&mut d, b, &[(290.0 + x, 374.0), (300.0 + x, 448.0)]);
    } }
    d
}

#[test]
fn animals_walk_by_leg_count_without_sliding() {
    for pairs in [1usize, 2, 3, 4] { for (k, _) in gait::GAITS {
        let d = beast(pairs);
        let mut e = engine(d.clone());
        let r = e.call("gait", &json!({"kind": k, "from": 0, "to": 72})).unwrap();
        assert_eq!(r["legs"], pairs * 2, "{k}");
        assert!(r["slip"].as_f64().unwrap() < 1.5, "{k} {pairs}: {r}");
        assert!(r["distance"].as_f64().unwrap() > 100.0, "{k} {r}");
        let feet: Vec<Id> = (0..pairs).flat_map(|p| (0..2).map(move |s| format!("w{p}{s}"))).map(|n| id(&d, &n, 0)).collect();
        let y0 = tip(&d, 0.0, feet[0]).1;
        let down: Vec<usize> = (0..72).map(|f| feet.iter().filter(|&&b| (tip(&e.doc, f as f32, b).1 - y0).abs() < 2.5).count()).collect();
        for f in 0..72 { for &b in &feet { assert!(tip(&e.doc, f as f32, b).1 < y0 + 3.0, "{k} {pairs} إطار {f}: تحت الأرض"); } }
        if *k == "walk" { assert!(down.iter().all(|n| *n >= pairs), "المشي دائماً نص الأرجل عالأرض: {pairs} {down:?}"); }
        if *k == "hop" || (*k == "run" && pairs == 2) { assert!(down.iter().any(|n| *n == 0), "{k} {pairs}: مرحلة طيران {down:?}"); }
    } }
    // عكس وجهه: ينقلب ويمشي للجهة الثانية
    let mut e = engine(beast(2));
    e.call("gait", &json!({"kind": "walk", "from": 0, "to": 72, "direction": -1})).unwrap();
    let h = id(&e.doc, "head", 0); let r = id(&e.doc, "B1", 0);
    let x = |f: f32, b: Id| { let i = e.doc.bone_index(b).unwrap(); rig::world(&e.doc, &anim::evaluate(&e.doc, f).locals)[i].tx };
    assert!(x(10.0, h) < x(10.0, r) && x(70.0, r) < x(0.0, r) - 80.0);
}

/// شخصية إيدينها كلها على IK تحچي عادي (بدون إشارة إيد)، وما يطيح المحرك.
#[test]
fn talking_works_when_every_arm_is_on_ik() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/main/assets/examples");
    let dir = if std::path::Path::new(dir).exists() { dir.to_string() } else { "/home/user/risha-studio/app/src/main/assets/examples".into() };
    let (mut seen, mut hands) = (0, 0);
    for e in std::fs::read_dir(dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "risha")) {
        let Ok((mut e, _)) = risha_core::Engine::from_bytes(&std::fs::read(e.path()).unwrap()) else { continue };
        let Some(jaw) = e.doc.bones.last().map(|b| b.id) else { continue };
        let ask = serde_json::json!({"text": "هلو شباب شلونكم", "start": 0, "blink": true, "head": true, "hands": true, "bone": jaw});
        let doc = e.doc.clone();
        let had = e.call("speak", &ask).unwrap()["body"].as_array().is_some_and(|b| b.iter().any(|x| x == "hands"));
        e.doc = doc;
        if !had { continue; }
        hands += 1;
        for i in 0..e.doc.bones.len() { let id = e.doc.bones[i].id; if let Some(p) = e.doc.bones[i].parent { let n = e.doc.ik_chains.len() as u64 + 9000; e.doc.ik_chains.push(serde_json::from_value(serde_json::json!({"id": n, "name": "ik", "bones": [p, id], "target": id, "bend": 1, "mix": 1.0})).unwrap()); } }
        let r = e.call("speak", &ask).unwrap();
        assert!(!r["body"].as_array().unwrap().iter().any(|x| x == "hands"));
        seen += 1;
    }
    assert!(seen > 0 && seen == hands, "{seen} {hands}");
}
