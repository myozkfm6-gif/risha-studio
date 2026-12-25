//! الأرشيفات المقسومة وRAR وملفات مايا النصية.
use risha_core::import::{import_any, pack::import_paths};
use std::path::PathBuf;

fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("risha_pack_{n}_{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
fn png(w: u32, h: u32) -> Vec<u8> { let mut o = vec![]; { let mut e = png::Encoder::new(&mut o, w, h); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); let d: Vec<u8> = (0..w * h * 4).map(|i| (i * 2654435761u32 >> 24) as u8 | 1).collect(); e.write_header().unwrap().write_image_data(&d).unwrap(); } o }
fn zip_of(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, b) in files { z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(b).unwrap(); }
    z.finish().unwrap().into_inner()
}

const MA: &str = r#"//Maya ASCII 2023 scene
createNode transform -n "body_geo";
createNode mesh -n "bodyShape" -p "body_geo";
createNode mesh -n "bodyShapeOrig" -p "body_geo";
	setAttr ".io" yes;
	setAttr -s 4 ".vt[0:3]"  0 0 0 2 0 0 2 10 0 0 10 0;
	setAttr -s 4 ".ed[0:3]"  0 1 0 1 2 0 2 3 0 3 0 0;
	setAttr ".fc[0]" -type "polyFaces" 
		f 4 0 1 2 3;
createNode joint -n "pelvis";
createNode joint -n "spine" -p "pelvis";
createNode skinCluster -n "sk";
	setAttr -s 4 ".wl[0:3].w"  1 0 1  1 0 1  2 0 0.5 1 0.5  1 1 1;
	setAttr ".pm[0]" -type "matrix" 1 0 0 0 0 1 0 0 0 0 1 0 -1 0 0 1;
	setAttr ".pm[1]" -type "matrix" 1 0 0 0 0 1 0 0 0 0 1 0 -1 -5 0 1;
createNode lambert -n "red";
	setAttr ".c" -type "float3" 1 0 0 ;
createNode shadingEngine -n "redSG";
connectAttr "bodyShapeOrig.w" "sk.ip[0].ig";
connectAttr "pelvis.wm" "sk.ma[0]";
connectAttr "spine.wm" "sk.ma[1]";
connectAttr "bodyShape.iog" "redSG.dsm" -na;
connectAttr "red.oc" "redSG.ss";
"#;

#[test]
fn maya_ascii_opens_with_bones_and_colour() {
    let (b, fmt, _) = import_any("t.ma", MA.as_bytes()).unwrap();
    assert!(fmt.contains("Maya"));
    let e = risha_core::Engine::from_bytes(&b).unwrap().0;
    assert_eq!(e.doc.bones.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["pelvis", "spine"]);
    assert_eq!(e.doc.bones[1].parent, Some(e.doc.bones[0].id));
    assert!(e.doc.layers.iter().all(|l| l.image.as_ref().map_or(false, |i| i.mesh.is_some())));
    assert!(import_any("x.ma", b"//Maya ASCII 2023 scene\ncreateNode transform -n \"a\";\n").unwrap_err().contains("ما بيه جسم"));
}

#[test]
fn split_archives_join_and_say_what_is_missing() {
    let d = dir("split");
    let z = zip_of(&[("a.png", png(64, 48)), ("في/b.png", png(30, 90)), ("maya/t.ma", MA.into())]);
    // تقسيم خام ‎.001 .002 .003‎
    let n = z.len() / 3 + 1;
    let raw: Vec<(String, PathBuf)> = z.chunks(n).enumerate().map(|(i, c)| { let p = d.join(format!("r{i}")); std::fs::write(&p, c).unwrap(); (format!("x.zip.{:03}", i + 1), p) }).collect();
    let r = import_paths(&raw, &d).unwrap();
    assert!(r[0].1.contains("Maya"));
    let e = import_paths(&[raw[0].clone(), raw[2].clone()], &d).unwrap_err();
    assert!(e.contains("002"), "{e}");
    // zip مقسوم رسمياً: فهرسه يذكر رقم القرص ومكان نسبي بيه
    let imgs = zip_of(&[("a.png", png(64, 48)), ("b.png", png(30, 90))]);
    let cd = u32::from_le_bytes(imgs[imgs.len() - 6..imgs.len() - 2].try_into().unwrap()) as usize;
    let second = { let i = imgs[4..].windows(4).position(|w| w == b"PK\x03\x04").unwrap() + 4; i };
    let mut last = imgs[second..].to_vec();
    let (mut k, end) = (cd - second, last.len() - 22);
    while &last[k..k + 4] == b"PK\x01\x02" {
        let off = u32::from_le_bytes(last[k + 42..k + 46].try_into().unwrap()) as usize;
        if off >= second { last[k + 34] = 1; last[k + 42..k + 46].copy_from_slice(&((off - second) as u32).to_le_bytes()); }
        k += 46 + [28, 30, 32].iter().map(|x| u16::from_le_bytes(last[k + x..k + x + 2].try_into().unwrap()) as usize).sum::<usize>();
    }
    last[end + 4] = 1; last[end + 6] = 1; last[end + 16..end + 20].copy_from_slice(&((cd - second) as u32).to_le_bytes());
    let (p1, p2) = (d.join("p1"), d.join("p2")); std::fs::write(&p1, &imgs[..second]).unwrap(); std::fs::write(&p2, &last).unwrap();
    let (a, b) = (("حمود.z01".to_string(), p1), ("حمود.zip".to_string(), p2));
    let r = import_paths(&[b.clone(), a.clone()], &d).unwrap();
    let e = risha_core::Engine::from_bytes(&r[0].0).unwrap().0;
    assert_eq!(e.doc.layers.len(), 2);
    assert!(import_paths(&[b], &d).unwrap_err().contains("مقسوم إلى 2"));
    assert!(import_paths(&[a], &d).unwrap_err().contains("حدد كل الأجزاء"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn nested_archive_and_rar_open() {
    let d = dir("rar");
    let inner = zip_of(&[("t.ma", MA.into())]);
    let p = d.join("o"); std::fs::write(&p, zip_of(&[("in/x.zip", inner), ("in/y.zip", zip_of(&[("a.png", png(20, 20)), ("k.png", png(40, 20))]))])).unwrap();
    assert_eq!(import_paths(&[("o.zip".into(), p)], &d).unwrap().len(), 2);
    let rar = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/version.rar");
    let e = import_paths(&[("v.rar".into(), rar)], &d).unwrap_err();
    assert!(e.contains("الحزمة انفتحت"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

/// حزمة بلندر ويا صور مختلفة الحجم: الرسالة تكول المشكلة بصيغة بلندر، مو «الصور مو بنفس الحجم».
#[test]
fn a_blender_bundle_says_blender() {
    use std::io::Write;
    let d = std::env::temp_dir().join(format!("risha_blend_{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
    let p = d.join("a.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    let o = zip::write::SimpleFileOptions::default();
    for (n, b) in [("x/char.blend", &b"BLENDER-v290"[..]), ("x/a.png", b"no"), ("x/tools.zip", b"PK")] { z.start_file(n, o).unwrap(); z.write_all(b).unwrap(); }
    z.finish().unwrap();
    let e = risha_core::import::pack::import_paths(&[("a.zip".into(), p.clone())], &d).err().unwrap();
    assert!(e.contains("Blender") && e.contains("FBX"), "{e}");
    let e = risha_core::import::import_any("a.zip", &std::fs::read(&p).unwrap()).err().unwrap();
    assert!(e.contains("Blender") && e.contains("FBX"), "{e}");
    std::fs::remove_dir_all(&d).ok();
}
