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
