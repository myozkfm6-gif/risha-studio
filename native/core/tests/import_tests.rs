use risha_core::import::import_any;
use risha_core::io;

fn open(b: &[u8]) -> risha_core::model::Document { io::decode(b).unwrap().doc }

#[test]
fn svg_keeps_vector_paths_and_layers() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
      <g id="sky"><rect width="200" height="50" fill="#3366ff"/></g>
      <g id="hero"><circle cx="100" cy="70" r="20" fill="#ff0000" stroke="#000" stroke-width="2"/><path d="M10 90 C 40 60, 60 60, 90 90" stroke="#00aa00" fill="none"/></g>
    </svg>"##;
    let (b, fmt, _) = import_any("t.svg", svg).unwrap();
    assert_eq!(fmt, "SVG");
    let d = open(&b);
    assert_eq!(d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), vec!["sky", "hero"]);
    let hero = &d.layers[1].cells[0].strokes;
    assert_eq!(hero.len(), 2);
    assert_eq!(hero[0].fill, Some(0xFFFF0000));
    assert!(hero[0].points.len() > 8 && hero[1].fill.is_none() && hero[1].width > 0.0);
}

#[test]
fn lottie_layers_become_animated_bones() {
    let j = br#"{"v":"5.7","fr":30,"ip":0,"op":30,"w":100,"h":100,"layers":[
      {"ty":4,"ind":1,"nm":"box","ip":0,"op":30,"st":0,
       "ks":{"p":{"a":1,"k":[{"t":0,"s":[10,50,0]},{"t":29,"s":[90,50,0]}]},"a":{"k":[0,0,0]},"s":{"k":[100,100,100]},"r":{"k":0},"o":{"k":100}},
       "shapes":[{"ty":"gr","it":[{"ty":"rc","p":{"k":[0,0]},"s":{"k":[10,10]},"r":{"k":0}},{"ty":"fl","c":{"k":[1,0,0,1]},"o":{"k":100}},{"ty":"tr","p":{"k":[0,0]},"a":{"k":[0,0]},"s":{"k":[100,100]},"r":{"k":0},"o":{"k":100}}]}]}]}"#;
    let (b, fmt, _) = import_any("t.json", j).unwrap();
    assert_eq!(fmt, "Lottie");
    let d = open(&b);
    assert_eq!(d.bones.len(), 1);
    assert_eq!(d.frames, 30);
    let x = d.tracks.iter().find(|t| t.channel == risha_core::model::Channel::X).expect("x track");
    assert!((x.keys.first().unwrap().value - 10.0).abs() < 0.01 && (x.keys.last().unwrap().value - 90.0).abs() < 0.5);
    let s = &d.layers[0].cells[0].strokes[0];
    assert_eq!(s.fill, Some(0xFFFF0000));
    // الخط بإحداثيات المشهد بوضع الراحة (حول 10,50)
    assert!(s.points.iter().all(|p| (p.x - 10.0).abs() <= 5.01 && (p.y - 50.0).abs() <= 5.01));
}

#[test]
fn gif_frames_keep_timing() {
    let mut out = Vec::new();
    {
        let mut e = gif::Encoder::new(&mut out, 4, 4, &[0, 0, 0, 255, 255, 255]).unwrap();
        for i in 0..3u8 {
            let mut f = gif::Frame::from_indexed_pixels(4, 4, vec![i % 2; 16], None);
            f.delay = 10;
            e.write_frame(&f).unwrap();
        }
    }
    let (b, fmt, _) = import_any("a.gif", &out).unwrap();
    assert_eq!(fmt, "GIF");
    let d = open(&b);
    let t = d.tracks.iter().find(|t| t.channel == risha_core::model::Channel::Frame).unwrap();
    assert_eq!(t.keys.len(), 3);
    assert_eq!(d.layers[0].image.as_ref().unwrap().regions.len(), 3);
}

#[test]
fn closed_formats_get_honest_message() {
    let e = import_any("scene.blend", b"BLENDER-v300").err().unwrap();
    assert!(e.contains("Blender"));
    let e = import_any("x.moho", b"anything").err().unwrap();
    assert!(e.contains("Moho"));
    assert!(import_any("x.bin", b"\x00\x01garbage").is_err());
}

/// مفاتيح Lottie بزمن التركيبة: طبقة تبدأ متأخرة (st=20) تتحرك بوقتها الصحيح،
/// وطبقة تركيب فرعي بتمطيط sr=2 تبطّئ محتواها للنص.
#[test]
fn lottie_layer_start_and_stretch_follow_comp_time() {
    let box_ = |ind: i64, st: f32, from: f32, to: f32, t0: f32, t1: f32| format!(r#"{{"ty":4,"ind":{ind},"nm":"b{ind}","ip":0,"op":60,"st":{st},
       "ks":{{"p":{{"a":1,"k":[{{"t":{t0},"s":[{from},50,0]}},{{"t":{t1},"s":[{to},50,0]}}]}},"a":{{"k":[0,0,0]}},"s":{{"k":[100,100,100]}},"r":{{"k":0}},"o":{{"k":100}}}},
       "shapes":[{{"ty":"rc","p":{{"k":[0,0]}},"s":{{"k":[4,4]}},"r":{{"k":0}}}},{{"ty":"fl","c":{{"k":[1,0,0,1]}},"o":{{"k":100}}}}]}}"#);
    let j = format!(r#"{{"v":"5.7","fr":30,"ip":0,"op":60,"w":100,"h":100,
      "assets":[{{"id":"c","layers":[{}]}}],
      "layers":[{},{{"ty":0,"ind":9,"nm":"pre","refId":"c","ip":0,"op":60,"st":0,"sr":2,"w":100,"h":100,
        "ks":{{"p":{{"k":[0,0,0]}},"a":{{"k":[0,0,0]}},"s":{{"k":[100,100,100]}},"r":{{"k":0}},"o":{{"k":100}}}}}}]}}"#,
        box_(1, 0.0, 0.0, 100.0, 0.0, 20.0), box_(2, 20.0, 0.0, 100.0, 20.0, 40.0));
    let (b, _, _) = import_any("t.json", j.as_bytes()).unwrap();
    let d = open(&b);
    let xs = |name: &str| -> Vec<(f32, f32)> {
        let bone = d.bones.iter().find(|x| x.name == name).unwrap().id;
        d.tracks.iter().find(|t| t.target == risha_core::model::Target::Bone(bone) && t.channel == risha_core::model::Channel::X)
            .unwrap().keys.iter().map(|k| (k.frame, k.value)).collect()
    };
    // st=20 والمفاتيح عند 20..40 بزمن التركيبة: تبدأ الحركة عند الإطار 20 وتخلص عند 40
    let b2 = xs("b2");
    let at = |v: &[(f32, f32)], f: f32| v.iter().rev().find(|k| k.0 <= f).unwrap().1;
    assert!(at(&b2, 19.0) < 1.0 && (at(&b2, 40.0) - 100.0).abs() < 0.5, "{b2:?}");
    // داخل تركيب sr=2: الحركة 0..20 تاخذ 40 إطار
    let b1 = xs("b1");
    assert!((at(&b1, 20.0) - 50.0).abs() < 3.0 && (at(&b1, 40.0) - 100.0).abs() < 0.5, "{b1:?}");
}

fn png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
    risha_core::raster::encode_png(&risha_core::raster::Rgba { w, h, px: c.iter().copied().cycle().take((w * h * 4) as usize).collect() })
}

fn zip_of(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (n, b) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

/// Spine: عظام + قطع من أطلس (بيها قطعة مدوّرة) + حركة دوران + IK بعظمتين ينحسب مفاتيح.
#[test]
fn spine_bones_atlas_animation_and_ik() {
    use risha_core::model::*;
    let json = br#"{"skeleton":{"spine":"4.2.0","fps":30},
      "bones":[{"name":"root"},{"name":"hip","parent":"root","y":100},
        {"name":"thigh","parent":"hip","length":50,"rotation":-90},{"name":"shin","parent":"thigh","x":50,"length":50},
        {"name":"target","parent":"root","x":30,"y":20}],
      "slots":[{"name":"body","bone":"hip","attachment":"body"},{"name":"leg","bone":"thigh","attachment":"leg"}],
      "skins":[{"name":"default","attachments":{"body":{"body":{"width":40,"height":20}},"leg":{"leg":{"x":25,"width":50,"height":10}}}}],
      "ik":[{"name":"leg-ik","bones":["thigh","shin"],"target":"target"}],
      "animations":{"wave":{"bones":{"hip":{"rotate":[{"time":0,"value":0},{"time":1,"value":30}]}}}}}"#;
    let atlas = b"page.png\nsize: 64,64\nfilter: Linear,Linear\nbody\n  rotate: false\n  xy: 0, 0\n  size: 40, 20\n  orig: 40, 20\n  offset: 0, 0\n  index: -1\nleg\n  rotate: true\n  xy: 0, 24\n  size: 50, 10\n  orig: 50, 10\n  offset: 0, 0\n  index: -1\n".to_vec();
    let z = zip_of(&[("hero.json", json.to_vec()), ("hero.atlas", atlas), ("page.png", png(64, 64, [200, 30, 30, 255]))]);
    let (b, fmt, notes) = import_any("hero.zip", &z).unwrap();
    assert_eq!(fmt, "Spine");
    let d = open(&b);
    assert_eq!(d.bones.len(), 5);
    assert_eq!(d.layers.len(), 2);
    // القطعة المدوّرة رجعت لحجمها الأصلي 50×10
    let leg = d.layers.iter().find(|l| l.name.starts_with("leg")).unwrap();
    let a = d.assets.iter().find(|x| x.id == leg.image.as_ref().unwrap().asset).unwrap();
    assert_eq!((a.width, a.height), (50, 10));
    assert!(d.meta.get("anim.wave").is_some());
    // الدوران مقلوب (Spine محور y لفوق): 30° تصير -30°
    let hip = d.bones.iter().find(|b| b.name == "hip").unwrap().id;
    let rot = d.tracks.iter().find(|t| t.target == Target::Bone(hip) && t.channel == Channel::Rot).unwrap();
    assert!((rot.keys.iter().map(|k| k.value).fold(0f32, |m, v| m.min(v)) + 30f32.to_radians()).abs() < 0.02);
    // IK انحسب: طرف الساق يوصل للهدف
    assert!(notes.iter().any(|n| n.contains("IK")));
    let pose = risha_core::anim::evaluate(&d, 0.0);
    let w = risha_core::rig::world(&d, &pose.locals);
    let si = d.bones.iter().position(|b| b.name == "shin").unwrap();
    let ti = d.bones.iter().position(|b| b.name == "target").unwrap();
    let tip = w[si].apply(50.0, 0.0);
    assert!((tip.0 - w[ti].tx).hypot(tip.1 - w[ti].ty) < 2.0, "tip {:?} target {:?}", tip, (w[ti].tx, w[ti].ty));
}

/// DragonBones: الهيكل الرئيسي، أطلس ‎_tex‎، تبديل القطع بالحركة، واللوحة تلم كل الإطارات.
#[test]
fn dragonbones_armature_texture_and_slot_switch() {
    use risha_core::model::*;
    let ske = br#"{"frameRate":24,"armature":[
      {"name":"tiny","bone":[{"name":"r"}],"slot":[],"skin":[]},
      {"name":"bot","frameRate":24,"bone":[{"name":"root"},{"name":"arm","parent":"root","length":40,"transform":{"x":10,"y":-20}}],
       "slot":[{"name":"hand","parent":"arm","displayIndex":0}],
       "skin":[{"slot":[{"name":"hand","display":[{"name":"open","transform":{"x":20}},{"name":"fist","transform":{"x":20}}]}]}],
       "animation":[{"name":"punch","duration":24,
         "bone":[{"name":"arm","translateFrame":[{"duration":12,"tweenEasing":0,"x":0},{"duration":12,"tweenEasing":0,"x":300},{"duration":0,"x":0}]}],
         "slot":[{"name":"hand","displayFrame":[{"duration":12,"value":0},{"duration":12,"value":1}]}]}]}]}"#;
    let tex = br#"{"imagePath":"bot_tex.png","SubTexture":[{"name":"open","x":0,"y":0,"width":16,"height":16},{"name":"fist","x":16,"y":0,"width":12,"height":12}]}"#;
    let z = zip_of(&[("bot_ske.json", ske.to_vec()), ("bot_tex.json", tex.to_vec()), ("bot_tex.png", png(32, 16, [20, 120, 220, 255]))]);
    let (b, fmt, _) = import_any("bot.zip", &z).unwrap();
    assert_eq!(fmt, "DragonBones");
    let d = open(&b);
    assert_eq!(d.name, "bot");
    assert_eq!(d.layers.len(), 2);
    let fist = d.layers.iter().find(|l| l.name.ends_with("fist")).unwrap();
    assert_eq!(fist.opacity, 0.0);
    let op = d.tracks.iter().find(|t| t.target == Target::Layer(fist.id) && t.channel == Channel::Opacity).unwrap();
    assert!(op.keys.iter().any(|k| k.frame >= 12.0 && k.value > 0.9));
    // اللوحة كبرت حتى الذراع الي تتحرك 300 تبقى داخلها
    let ctx = risha_core::render::frame_ctx(&d, 24.0);
    let ai = d.bones.iter().position(|b| b.name == "arm").unwrap();
    assert!(ctx.world[ai].tx > 0.0 && ctx.world[ai].tx < d.width as f32, "x={} w={}", ctx.world[ai].tx, d.width);
}

#[test]
fn spine_without_images_explains_what_to_do() {
    let j = br#"{"skeleton":{"spine":"4.2"},"bones":[{"name":"root"}],"slots":[{"name":"a","bone":"root","attachment":"a"}],"skins":[{"name":"default","attachments":{"a":{"a":{"width":10,"height":10}}}}]}"#;
    let e = import_any("x.json", j).err().unwrap();
    assert!(e.contains("zip"), "{e}");
}

/// حزمة zip بيها أكثر من ملف ‎.moho‎: كل ملف يصير مشروع مستقل، والملف الخربان ينذكر بملاحظة.
#[test]
fn zip_with_many_moho_files_opens_each_project() {
    let proj = |w: u32| serde_json::json!({"project_data":{"width":w,"height":200,"fps":24,"start_frame":1,"end_frame":5},
        "layers":[{"type":"BoneLayer","name":"rig","visible":true,"skeleton":{"bones":[
            {"name":"b","parent":-1,"length":0.5,"anim_pos":{"type":"Vec2","when":[0],"val":[{"x":0,"y":0}]},
             "anim_angle":{"type":"Val","when":[0],"val":[0.0]}}]},"layers":[]}]}).to_string().into_bytes();
    let moho = |w| zip_of(&[("Project.mohoproj", proj(w))]);
    let z = zip_of(&[("lessons/one.moho", moho(300)), ("lessons/two.moho", moho(500)), ("lessons/bad.moho", b"xx".to_vec())]);
    let out = risha_core::import::import_many("course.zip", &z).unwrap();
    assert_eq!(out.len(), 2, "مشروعان صالحان");
    assert_eq!(open(&out[0].0).width, 300);
    assert_eq!(open(&out[1].0).width, 500);
    assert!(out[0].2.iter().any(|n| n.contains("bad.moho")), "ملاحظة بالملف الخربان: {:?}", out[0].2);
    // ملف واحد عادي يرجع مشروع واحد
    assert_eq!(risha_core::import::import_many("x.moho", &moho(320)).unwrap().len(), 1);
}

/// دمية Character Animator بدون رسمة PSD: رسالة واضحة بدل مشروع فارغ.
#[test]
fn puppet_without_psd_explains() {
    let z = zip_of(&[("Puppet/rig.json", b"{}".to_vec()), ("Puppet/art.ai", b"%PDF".to_vec())]);
    let e = import_any("Bob.puppet", &z).err().unwrap();
    assert!(e.contains("PSD") || e.contains("SVG"), "{e}");
}

/// شخصية تنضاف لمشهد ثاني بحجم أصغر ومقلوبة: كل نقطة مرسومة لازم تطلع بمكانها بالضبط (كفوف، تبديل، عظام ذكية، IK، فيزياء، حركة طبقات).
#[test]
fn composed_moho_characters_keep_every_point() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    if !dir.is_dir() { return; }
    for name in ["moho_officer", "set_moho_tony", "moho_char_walk", "set_moho_traveling_girl"] {
        let Ok(bytes) = std::fs::read(dir.join(format!("{name}.risha"))) else { continue };
        let ch = risha_core::io::decode(&bytes).unwrap().doc;
        let mut bg = risha_core::model::Document::new("bg", 1280, 720, ch.fps, ch.frames);
        bg.layers.clear();
        let bgb = risha_core::io::encode(&bg, &Default::default(), "t").unwrap();
        for (scale, dir) in [(0.5f32, 1.0f32), (0.4, -1.0)] {
            let (ax, ay, px, py) = (ch.width as f32 * 0.5, ch.height as f32, 600.0f32, 700.0f32);
            let r: risha_core::compose::Recipe = serde_json::from_value(serde_json::json!({"secs": ch.frames as f32 / ch.fps as f32, "scale": scale, "dir": dir, "anchor": [ax, ay], "place": [px, py]})).unwrap();
            let out = risha_core::io::decode(&risha_core::compose::compose(&bgb, &bytes, &r).unwrap()).unwrap().doc;
            assert_eq!(out.layers.len(), ch.layers.len());
            assert_eq!((out.switches.len(), out.smart_bones.len(), out.fx.len(), out.ik_chains.len(), out.controllers.len()), (ch.switches.len(), ch.smart_bones.len(), ch.fx.len(), ch.ik_chains.len(), ch.controllers.len()), "{name}");
            // تعبئة الأشكال بس (نقاط الخط الخارجي تتوزع حسب سُمكه فما تنقارن نقطة بنقطة)
            let thin = |d: &risha_core::model::Document| { let mut d = d.clone(); for s in d.layers.iter_mut().flat_map(|l| l.cells.iter_mut()).flat_map(|c| c.strokes.iter_mut()) { s.width = 0.0; } d };
            let (chf, outf) = (thin(&ch), thin(&out));
            let mut seen = 0;
            for f in [0.0, (ch.frames / 2) as f32, (ch.frames - 1) as f32] {
                let (a, b) = (risha_core::render::frame_ctx(&chf, f), risha_core::render::frame_ctx(&outf, f));
                for li in 0..ch.layers.len() {
                    let (p, q) = (risha_core::render::layer_shapes(&chf, &a, li, f as u32, None), risha_core::render::layer_shapes(&outf, &b, li, f as u32, None));
                    assert_eq!(p.is_empty(), q.is_empty(), "{name} {} إطار {f}", ch.layers[li].name);
                    assert_eq!(p.len(), q.len());
                    for (p, q) in p.iter().zip(&q) {
                        assert_eq!(p.len(), q.len()); seen += p.len();
                        for (u, v) in p.iter().zip(q) {
                            let (x, y) = (px + (u.0 - ax) * scale * dir, py + (u.1 - ay) * scale);
                            assert!((x - v.0).abs() < 1.5 && (y - v.1).abs() < 1.5, "{name} {} إطار {f}: {v:?} بدل {x},{y}", ch.layers[li].name);
                        }
                    }
                }
            }
            assert!(seen > 1000, "{name}: {seen} نقطة");
        }
    }
}

/// «شخصية من مشروع ثاني» داخل مشروع مفتوح: تنضاف بمكان فارغ وعلى نفس الأرض، تتحرك لوحدها، والتراجع يرجع المشروع مثل ما جان.
#[test]
fn add_character_lands_beside_and_undoes() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples");
    let (Ok(a), Ok(b)) = (std::fs::read(dir.join("moho_officer.risha")), std::fs::read(dir.join("set_moho_tony.risha"))) else { return };
    let mut e = risha_core::Engine::from_bytes(&a).unwrap().0;
    let before = e.doc.clone();
    let r = e.add_character(&b).unwrap();
    assert_eq!(e.doc.frames, before.frames);
    let list = e.call("characters", &serde_json::json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2, "{r} {list}");
    let bx = |i: usize| -> Vec<f64> { list[i]["bounds"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect() };
    let (p, q) = (bx(0), bx(1));
    assert!(p[2] < q[0] + 20.0 || q[2] < p[0] + 20.0, "ما يتداخلون: {p:?} {q:?}");
    assert!((p[3] - q[3]).abs() < 12.0, "نفس الأرض: {p:?} {q:?}");
    for b in [&p, &q] { assert!(b[0] > -5.0 && b[2] < e.doc.width as f64 + 5.0, "داخل اللوحة {b:?}"); }
    e.call("undo", &serde_json::json!({})).unwrap();
    assert_eq!(e.doc.layers.len(), before.layers.len());
    assert_eq!(e.doc.bones.len(), before.bones.len());
}

/// صورة JPG أو WebP داخل ملف المشروع لازم تنفك للتصدير (مو بس PNG)
#[test]
fn project_assets_decode_jpg_and_webp() {
    let raw = std::collections::HashMap::from([
        (1u64, include_bytes!("data/live_boy.jpg").to_vec()),
        (2u64, include_bytes!("data/live_boy.webp").to_vec()),
        (3u64, b"ID3 not an image".to_vec()),
    ]);
    let out = risha_core::raster::decode_assets(&raw);
    assert_eq!(out.len(), 2, "الصوت مو صورة، والصورتين لازم تنفك");
    for i in [1, 2] { assert!(out[&i].w > 10 && out[&i].px.len() == (out[&i].w * out[&i].h * 4) as usize); }
}
