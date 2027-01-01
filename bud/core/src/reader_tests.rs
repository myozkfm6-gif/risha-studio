//! كل صيغة بملف صغير، وبعدها نفس الملفات مقصوصة ومخربطة: لازم خطأ مرتب مو انهيار.
use crate::readers::*;
use crate::scene::Scene;

const CUBE_V: [[i32; 3]; 8] = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]];
const CUBE_Q: [[usize; 4]; 6] = [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];

fn png() -> Vec<u8> {
    let mut o = std::io::Cursor::new(vec![]);
    image::RgbaImage::from_fn(4, 4, |x, y| if y < 2 { image::Rgba([255, 0, 0, 255]) } else if x < 2 { image::Rgba([0, 255, 0, 255]) } else { image::Rgba([0, 0, 255, 255]) }).write_to(&mut o, image::ImageFormat::Png).unwrap();
    o.into_inner()
}
fn zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut o, mut dir) = (vec![], vec![]);
    for (n, b) in files {
        let at = o.len() as u32;
        let p = miniz_oxide::deflate::compress_to_vec(b, 6);
        let tail = |o: &mut Vec<u8>| { o.extend([20, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0]); o.extend((p.len() as u32).to_le_bytes()); o.extend((b.len() as u32).to_le_bytes()); o.extend((n.len() as u16).to_le_bytes()); o.extend([0, 0]); };
        o.extend(b"PK\x03\x04"); tail(&mut o); o.extend(n.as_bytes()); o.extend(&p);
        dir.extend(b"PK\x01\x02\x14\0"); tail(&mut dir); dir.extend([0; 10]); dir.extend(at.to_le_bytes()); dir.extend(n.as_bytes());
    }
    let (at, n) = (o.len() as u32, files.len() as u16);
    o.extend(&dir); o.extend(b"PK\x05\x06\0\0\0\0"); o.extend(n.to_le_bytes()); o.extend(n.to_le_bytes()); o.extend((dir.len() as u32).to_le_bytes()); o.extend(at.to_le_bytes()); o.extend([0, 0]);
    o
}
fn obj() -> String {
    let mut s = String::from("mtllib a.mtl\no صندوق\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n");
    for v in CUBE_V { s += &format!("v {} {} {}\n", v[0], v[1], v[2]); }
    for (i, q) in CUBE_Q.iter().enumerate() { s += &format!("usemtl {}\nf {}/1 {}/2 {}/3 {}/4\n", if i == 0 { "صورة" } else { "احمر" }, q[0] + 1, q[1] + 1, q[2] + 1, q[3] + 1); }
    s
}
fn mtl() -> String { "newmtl احمر\nKd 0.9 0.1 0.1\nnewmtl صورة\nKd 1 1 1\nmap_Kd tex/a.png\n".into() }

fn gltf(skin: bool) -> Vec<u8> {
    let mut b: Vec<u8> = vec![];
    for v in CUBE_V { for c in v { b.extend((c as f32).to_le_bytes()); } } // 96
    for q in CUBE_Q { for k in [0, 1, 2, 0, 2, 3] { b.extend((q[k] as u16).to_le_bytes()); } } // 72
    for i in 0..8 { b.extend([(i / 4) as u8, 0, 0, 0]); } // 32
    for _ in 0..8 { b.extend([255, 0, 0, 0]); } // 32
    let node = if skin { r#"{"mesh":0,"name":"جسم","skin":0},{"name":"جذر","translation":[0.5,0,0],"children":[2]},{"name":"راس","translation":[0,0.5,0]}"# } else { r#"{"mesh":0,"name":"جسم","translation":[5,0,0]}"# };
    let attr = if skin { r#","JOINTS_0":2,"WEIGHTS_0":3"# } else { "" };
    format!(r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0{}]}}],"nodes":[{node}],"skins":[{{"joints":[1,2]}}],"materials":[{{"name":"م","pbrMetallicRoughness":{{"baseColorFactor":[1,0,0,1],"metallicFactor":0.5}}}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0{attr}}},"indices":1,"material":0}}]}}],"buffers":[{{"byteLength":{},"uri":"a.bin"}}],
"bufferViews":[{{"buffer":0,"byteLength":96}},{{"buffer":0,"byteOffset":96,"byteLength":72}},{{"buffer":0,"byteOffset":168,"byteLength":32}},{{"buffer":0,"byteOffset":200,"byteLength":32}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":8,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":36,"type":"SCALAR"}},{{"bufferView":2,"componentType":5121,"count":8,"type":"VEC4"}},{{"bufferView":3,"componentType":5121,"normalized":true,"count":8,"type":"VEC4"}}]}}"#, if skin { ",1" } else { "" }, b.len()).into_bytes().into_iter().chain([0]).chain(b).collect()
}
/// (json، bin)
fn split(v: Vec<u8>) -> (Vec<u8>, Vec<u8>) { let i = v.iter().position(|b| *b == 0).unwrap(); (v[..i].to_vec(), v[i + 1..].to_vec()) }

fn usda() -> String {
    let p: Vec<String> = CUBE_V.iter().map(|v| format!("({}, {}, {})", v[0], v[1], v[2])).collect(); let q: Vec<String> = CUBE_Q.iter().flatten().map(|v| v.to_string()).collect();
    format!("#usda 1.0\n(\n upAxis = \"Z\"\n)\ndef Xform \"Root\"\n{{\n double3 xformOp:translate = (1, 2, 3)\n uniform token[] xformOpOrder = [\"xformOp:translate\"]\n def Mesh \"Box\" (\n  prepend apiSchemas = [\"MaterialBindingAPI\"]\n )\n {{\n  int[] faceVertexCounts = [4,4,4,4,4,4]\n  int[] faceVertexIndices = [{}]\n  point3f[] points = [{}]\n  rel material:binding = </Root/M>\n }}\n def Material \"M\"\n {{\n  token outputs:surface.connect = </Root/M/S.outputs:surface>\n  def Shader \"S\"\n  {{\n   uniform token info:id = \"UsdPreviewSurface\"\n   color3f inputs:diffuseColor = (0.1, 0.8, 0.2)\n  }}\n }}\n}}\n", q.join(", "), p.join(", "))
}
fn fbx_text() -> String {
    let p: Vec<String> = CUBE_V.iter().flatten().map(|v| v.to_string()).collect(); let q: Vec<String> = CUBE_Q.iter().flat_map(|q| [q[0] as i32, q[1] as i32, q[2] as i32, -(q[3] as i32) - 1]).map(|v| v.to_string()).collect();
    format!("; FBX 7.4.0 project file\nObjects:  {{\n\tGeometry: 10, \"Geometry::\", \"Mesh\" {{\n\t\tVertices: *24 {{\n\t\t\ta: {}\n\t\t}}\n\t\tPolygonVertexIndex: *24 {{\n\t\t\ta: {}\n\t\t}}\n\t}}\n\tModel: 20, \"Model::Box\", \"Mesh\" {{\n\t\tProperties70:  {{\n\t\t\tP: \"Lcl Scaling\", \"Lcl Scaling\", \"\", \"A\",2,1,1\n\t\t}}\n\t}}\n\tMaterial: 30, \"Material::Red\", \"\" {{\n\t\tProperties70:  {{\n\t\t\tP: \"DiffuseColor\", \"Color\", \"\", \"A\",0.9,0.1,0.1\n\t\t}}\n\t}}\n}}\nConnections:  {{\n\tC: \"OO\",10,20\n\tC: \"OO\",20,0\n\tC: \"OO\",30,20\n}}\n", p.join(","), q.join(","))
}
fn vox() -> Vec<u8> {
    let c = |id: &[u8], b: Vec<u8>| [id, &(b.len() as u32).to_le_bytes(), &[0; 4], &b].concat();
    let size = [2u32, 1, 1].iter().flat_map(|v| v.to_le_bytes()).collect(); let xyz = [vec![2, 0, 0, 0], vec![0, 0, 0, 1], vec![1, 0, 0, 2]].concat();
    [b"VOX ".to_vec(), 150u32.to_le_bytes().to_vec(), b"MAIN".to_vec(), vec![0; 8], c(b"SIZE", size), c(b"XYZI", xyz)].concat()
}
fn tds() -> Vec<u8> {
    let c = |id: u16, b: Vec<u8>| [id.to_le_bytes().to_vec(), (b.len() as u32 + 6).to_le_bytes().to_vec(), b].concat();
    let mut v = 8u16.to_le_bytes().to_vec(); for p in CUBE_V { for x in p { v.extend((x as f32).to_le_bytes()); } }
    let mut f = 12u16.to_le_bytes().to_vec(); for q in CUBE_Q { for t in [[0, 1, 2], [0, 2, 3]] { for k in t { f.extend((q[k] as u16).to_le_bytes()); } f.extend([0, 0]); } }
    let mut g = b"Red\0".to_vec(); g.extend(12u16.to_le_bytes()); for i in 0..12u16 { g.extend(i.to_le_bytes()); } f.extend(c(0x4130, g));
    let mat = c(0xafff, [c(0xa000, b"Red\0".to_vec()), c(0xa020, c(0x11, vec![230, 20, 20]))].concat());
    c(0x4d4d, c(0x3d3d, [mat, c(0x4000, [b"Box\0".to_vec(), c(0x4100, [c(0x4110, v), c(0x4120, f)].concat())].concat())].concat()))
}
fn lwo() -> Vec<u8> {
    let c = |id: &[u8], b: Vec<u8>| [id.to_vec(), (b.len() as u32).to_be_bytes().to_vec(), b].concat();
    let mut p = vec![]; for v in CUBE_V { for x in v { p.extend((x as f32).to_be_bytes()); } } let mut q = b"FACE".to_vec(); let mut t = b"SURF".to_vec();
    for (i, f) in CUBE_Q.iter().enumerate() { q.extend(4u16.to_be_bytes()); for k in f { q.extend((*k as u16).to_be_bytes()); } t.extend((i as u16).to_be_bytes()); t.extend([0, 0]); }
    let mut s = b"Red\0\0\0COLR".to_vec(); s.extend(14u16.to_be_bytes()); for x in [0.9f32, 0.1, 0.1] { s.extend(x.to_be_bytes()); } s.extend([0, 0]);
    let body = [b"LWO2".to_vec(), c(b"TAGS", b"Red\0".to_vec()), c(b"PNTS", p), c(b"POLS", q), c(b"PTAG", t), c(b"SURF", s)].concat(); [b"FORM".to_vec(), (body.len() as u32).to_be_bytes().to_vec(), body].concat()
}
fn ply(binary: bool, big: bool) -> Vec<u8> {
    let mut o = format!("ply\nformat {} 1.0\nelement vertex 8\nproperty float x\nproperty float y\nproperty float z\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nelement face 6\nproperty list uchar int vertex_indices\nend_header\n", if !binary { "ascii" } else if big { "binary_big_endian" } else { "binary_little_endian" }).into_bytes();
    for v in CUBE_V { if binary { for c in v { let b = (c as f32).to_le_bytes(); if big { o.extend(b.iter().rev()); } else { o.extend(b); } } o.extend([255, 0, 0]); } else { o.extend(format!("{} {} {} 255 0 0\n", v[0], v[1], v[2]).bytes()); } }
    for q in CUBE_Q { if binary { o.push(4); for k in q { let b = (k as i32).to_le_bytes(); if big { o.extend(b.iter().rev()); } else { o.extend(b); } } } else { o.extend(format!("4 {} {} {} {}\n", q[0], q[1], q[2], q[3]).bytes()); } }
    o
}
fn dae() -> String {
    let p: Vec<String> = CUBE_V.iter().flatten().map(|v| v.to_string()).collect(); let q: Vec<String> = CUBE_Q.iter().flatten().map(|v| v.to_string()).collect();
    format!("<?xml version=\"1.0\"?><COLLADA xmlns=\"http://www.collada.org/2005/11/COLLADASchema\"><asset><up_axis>Z_UP</up_axis></asset><library_effects><effect id=\"e\"><profile_COMMON><technique sid=\"c\"><lambert><diffuse><color>0.9 0.1 0.1 1</color></diffuse></lambert></technique></profile_COMMON></effect></library_effects><library_materials><material id=\"m\"><instance_effect url=\"#e\"/></material></library_materials><library_geometries><geometry id=\"g\" name=\"Box\"><mesh><source id=\"p\"><float_array id=\"pa\" count=\"24\">{}</float_array><technique_common><accessor source=\"#pa\" count=\"8\" stride=\"3\"/></technique_common></source><vertices id=\"v\"><input semantic=\"POSITION\" source=\"#p\"/></vertices><polylist material=\"s\" count=\"6\"><input semantic=\"VERTEX\" source=\"#v\" offset=\"0\"/><vcount>4 4 4 4 4 4</vcount><p>{}</p></polylist></mesh></geometry></library_geometries><library_visual_scenes><visual_scene id=\"vs\"><node id=\"n\"><scale>1 1 2</scale><instance_geometry url=\"#g\"><bind_material><technique_common><instance_material symbol=\"s\" target=\"#m\"/></technique_common></bind_material></instance_geometry></node></visual_scene></library_visual_scenes><scene><instance_visual_scene url=\"#vs\"/></scene></COLLADA>", p.join(" "), q.join(" "))
}

/// (اسم الملف، محتواه)
fn samples() -> Vec<(&'static str, Vec<u8>)> {
    let pts = |sep: &str| CUBE_V.iter().map(|v| format!("{} {} {}", v[0], v[1], v[2])).collect::<Vec<_>>().join(sep); let quads = |sep: &str, n: bool| CUBE_Q.iter().map(|q| format!("{}{} {} {} {}", if n { "4 " } else { "" }, q[0], q[1], q[2], q[3])).collect::<Vec<_>>().join(sep); let tri = |f: &dyn Fn([usize; 3]) -> String| CUBE_Q.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).map(f).collect::<String>();
    let (json, bin) = split(gltf(false)); let (sj, sb) = split(gltf(true));
    let model = format!("<?xml version=\"1.0\"?><model unit=\"millimeter\" xmlns=\"x\"><resources><basematerials id=\"5\"><base name=\"r\" displaycolor=\"#E61A1AFF\"/></basematerials><object id=\"1\" type=\"model\" pid=\"5\" pindex=\"0\"><mesh><vertices>{}</vertices><triangles>{}</triangles></mesh></object></resources><build><item objectid=\"1\" transform=\"1 0 0 0 1 0 0 0 3 0 0 0\"/></build></model>", CUBE_V.iter().map(|v| format!("<vertex x=\"{}\" y=\"{}\" z=\"{}\"/>", v[0], v[1], v[2])).collect::<String>(), tri(&|t| format!("<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2])));
    let amf = format!("<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices>{}</vertices><volume><color><r>0.9</r><g>0.1</g><b>0.1</b></color>{}</volume></mesh></object></amf>", CUBE_V.iter().map(|v| format!("<vertex><coordinates><x>{}</x><y>{}</y><z>{}</z></coordinates></vertex>", v[0], v[1], v[2])).collect::<String>(), tri(&|t| format!("<triangle><v1>{}</v1><v2>{}</v2><v3>{}</v3></triangle>", t[0], t[1], t[2])));
    let quad3d: String = CUBE_Q.iter().map(|q| { let mut s = "0\n3DFACE\n8\n0\n".to_string(); for (k, v) in q.iter().enumerate() { for a in 0..3 { s += &format!("{}\n{}\n", 10 * (a + 1) + k, CUBE_V[*v][a]); } } s }).collect();
    let face = |sep: &str| CUBE_Q.iter().map(|q| format!("{} {} {} {} -1", q[0], q[1], q[2], q[3])).collect::<Vec<_>>().join(sep);
    let smd = CUBE_Q.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).map(|t| format!("a.bmp\n{}", t.iter().map(|k| format!("0 {} {} {} 0 0 1 0 0\n", CUBE_V[*k][0], CUBE_V[*k][1], CUBE_V[*k][2])).collect::<String>())).collect::<String>();
    vec![
        ("a.zip", zip(&[("m/a.obj", obj().into_bytes()), ("m/a.mtl", mtl().into_bytes()), ("m/tex/a.png", png())])),
        ("g.zip", zip(&[("a.gltf", json), ("a.bin", bin)])), ("s.zip", zip(&[("a.gltf", sj), ("a.bin", sb)])),
        ("a.ply", ply(false, false)), ("b.ply", ply(true, false)), ("c.ply", ply(true, true)),
        ("a.off", format!("OFF\n8 6 0\n{}\n{}\n", pts("\n"), quads("\n", true)).into_bytes()),
        ("a.3mf", zip(&[("3D/3dmodel.model", model.into_bytes())])), ("a.amf", amf.into_bytes()), ("a.dae", dae().into_bytes()),
        ("a.x3d", format!("<X3D><Scene><Transform scale='1 2 1'><Shape><Appearance><Material diffuseColor='0.9 0.1 0.1'/></Appearance><IndexedFaceSet coordIndex='{}'><Coordinate point='{}'/></IndexedFaceSet></Shape></Transform></Scene></X3D>", face(" "), pts(" ")).into_bytes()),
        ("a.wrl", format!("#VRML V2.0 utf8\nDEF T Transform {{ scale 1 2 1 children [ Shape {{ appearance Appearance {{ material Material {{ diffuseColor 0.9 0.1 0.1 }} }} geometry IndexedFaceSet {{ coord Coordinate {{ point [ {} ] }} coordIndex [ {} ] }} }} ] }}", pts(", "), face(", ").replace(' ', ", ")).into_bytes()),
        ("a.vox", vox()), ("a.3ds", tds()), ("a.dxf", format!("0\nSECTION\n2\nENTITIES\n{quad3d}0\nENDSEC\n0\nEOF\n").into_bytes()),
        ("a.ac", format!("AC3Db\nMATERIAL \"r\" rgb 0.9 0.1 0.1  amb 0 0 0  emis 0 0 0  spec 0 0 0  shi 0  trans 0\nOBJECT world\nkids 1\nOBJECT poly\nname \"Box\"\nnumvert 8\n{}\nnumsurf 6\n{}kids 0\n", pts("\n"), CUBE_Q.iter().map(|q| format!("SURF 0x10\nmat 0\nrefs 4\n{}", q.iter().map(|k| format!("{k} 0 0\n")).collect::<String>())).collect::<String>()).into_bytes()),
        ("a.x", format!("xof 0303txt 0032\nMesh Box {{\n8;\n{};;\n6;\n{};;\nMeshMaterialList {{\n1;\n6;\n0,0,0,0,0,0;;\nMaterial Red {{\n0.9;0.1;0.1;1.0;;\n5.0;\n0.0;0.0;0.0;;\n0.0;0.0;0.0;;\n}}\n}}\n}}\n", CUBE_V.iter().map(|v| format!("{};{};{}", v[0], v[1], v[2])).collect::<Vec<_>>().join(";,\n"), CUBE_Q.iter().map(|q| format!("4;{},{},{},{}", q[0], q[1], q[2], q[3])).collect::<Vec<_>>().join(";,\n")).into_bytes()),
        ("a.lwo", lwo()), ("a.smd", format!("version 1\nnodes\n0 \"r\" -1\nend\ntriangles\n{smd}end\n").into_bytes()),
        ("a.usda", usda().into_bytes()), ("a.usdz", zip(&[("a.usda", usda().into_bytes())])), ("t.fbx", fbx_text().into_bytes()),
    ]
}

#[test]
fn every_format_opens() {
    for (name, data) in samples() {
        let p = read(name, &data, &vec![]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (mut tris, mut volume) = (0, 0.0);
        for q in &p.pieces {
            let (m, _) = build(q, &p.mats, &p.images, 2048, true).unwrap();
            tris += m.tris.len();
            volume += m.tris.iter().map(|t| { let [a, b, c] = t.map(|i| m.pos[i as usize]); crate::math::dot(a, crate::math::cross(b, c)) / 6.0 }).sum::<f32>();
            if name != "a.vox" { assert_eq!(m.pos.len(), 8, "{name}: الرؤوس ما التحمت"); }
        }
        assert_eq!(tris, if name == "a.vox" { 20 } else { 12 }, "{name}");
        // الحجم موجب = الأوجه لبره، وقيمته تثبت إن التكبير انطبق
        let want = match name { "a.3mf" => 3.0, "a.dae" | "a.x3d" | "a.wrl" | "a.vox" | "t.fbx" => 2.0, _ => 1.0 };
        assert!((volume - want).abs() < 1e-3, "{name}: الحجم {volume}");
        let mut s = Scene::default();
        let n = s.objects.len();
        s.import(name, &data).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(s.objects.len() > n, "{name}");
    }
}

#[test]
fn colours_images_and_bones_arrive() {
    let get = |n: &str| { let (name, data) = samples().into_iter().find(|s| s.0 == n).unwrap(); let p = read(name, &data, &vec![]).unwrap(); let (m, g) = build(&p.pieces[0], &p.mats, &p.images, 2048, true).unwrap(); (p, m, g) };
    let (p, m, _) = get("a.zip");
    assert_eq!(p.pieces[0].name, "صندوق"); assert_eq!(p.images.len(), 1); assert_eq!(m.paint.uv.len(), 36); assert_eq!(m.paint.slot.len(), 12); assert!(m.paint.texture.len() >= 256 * 256 * 4);
    // أول سطر بالنسيج = جوه الصورة: أخضر بعدين أزرق. والنص الفوق أحمر
    let side = ((m.paint.texture.len() / 4) as f32).sqrt() as usize; let at = |u: f32, v: f32| { let i = ((v * side as f32) as usize * side + (u * side as f32) as usize) * 4; [m.paint.texture[i], m.paint.texture[i + 1], m.paint.texture[i + 2]] };
    let uv = &m.paint.uv; let (lo, hi) = (uv[..3].iter().fold([9.0f32; 2], |a, b| [a[0].min(b[0]), a[1].min(b[1])]), uv[..3].iter().fold([-9.0f32; 2], |a, b| [a[0].max(b[0]), a[1].max(b[1])]));
    let mix = |u: f32, v: f32| at(lo[0] + (hi[0] - lo[0]) * u, lo[1] + (hi[1] - lo[1]) * v); assert_eq!((mix(0.2, 0.2), mix(0.8, 0.2), mix(0.5, 0.8)), ([0, 255, 0], [0, 0, 255], [255, 0, 0]));
    for n in ["a.3mf", "a.amf", "a.dae", "a.x3d", "a.wrl", "a.3ds", "a.ac", "a.x", "a.lwo", "t.fbx", "g.zip"] { let (_, m, _) = get(n); let c = m.paint.materials[0].color; assert!(c[0] > 0.85 && c[1] < 0.15, "{n}: {c:?}"); }
    for n in ["a.ply", "b.ply", "c.ply"] { assert_eq!(get(n).1.paint.colors[0], [1.0, 0.0, 0.0], "{n}"); }
    assert!(get("a.usda").1.paint.materials[0].color[1] > 0.7);
    let (p, _, g) = get("s.zip"); assert_eq!(p.bones.len(), 2); assert_eq!(p.bones[1], ("راس".to_string(), [0.5, 0.5, 0.0], Some(0))); assert_eq!(g.iter().map(|g| g.1.iter().sum::<f32>()).collect::<Vec<_>>(), vec![4.0, 4.0]);
}

#[test]
fn many_materials_and_images() {
    // ٢٠ لون بمجسم واحد: كلهم يطلعون بمكانهم
    let mut p = Piece { name: "ك".into(), ..Default::default() }; let mut mats = vec![];
    for i in 0..20u32 { let x = i as f32; p.pos.extend([[x, 0.0, 0.0], [x + 0.9, 0.0, 0.0], [x, 1.0, 0.0]]); p.face(&[i * 3, i * 3 + 1, i * 3 + 2], &[], Some(i)); mats.push(Mat::new("", [x / 20.0, 1.0 - x / 20.0, 0.5])); }
    let imgs = vec![Img { w: 2, h: 2, px: [10, 20, 30, 255].repeat(4) }, Img { w: 8, h: 8, px: [200, 100, 50, 255].repeat(64) }];
    for with in [false, true] {
        if with { mats[3].image = Some(0); mats[7].image = Some(1); for k in p.uv.iter_mut() { *k = [0.5, 0.5]; } }
        let (m, _) = build(&p, &mats, &imgs, 1024, true).unwrap(); let side = ((m.paint.texture.len() / 4) as f32).sqrt(); assert!(side <= 1024.0);
        for i in 0..20 { let u = m.paint.uv[i * 3]; let at = ((u[1] * side) as usize * side as usize + (u[0] * side) as usize) * 4; let got = &m.paint.texture[at..at + 3]; let want = match (with, i) { (true, 3) => [10, 20, 30], (true, 7) => [200, 100, 50], _ => mats[i].color.map(|c| (c * 255.0) as u8) }; assert_eq!(got, want, "{with} {i}"); }
    }
}

#[test]
fn broken_files_never_crash() {
    let mut seed = 7u32; let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; seed as usize };
    let mut all = samples(); let mut s = Scene::default(); s.add("م", crate::gen::cylinder(1.0, 2.0, 12)); all.push(("b.fbx", crate::formats::to_fbx(&s)));
    if let Ok(d) = std::env::var("BUD_SAMPLES") { for f in std::fs::read_dir(d).unwrap() { let f = f.unwrap().path(); let n: &'static str = Box::leak(f.file_name().unwrap().to_string_lossy().into_owned().into_boxed_str()); all.push((n, std::fs::read(f).unwrap())); } }
    for (name, data) in all {
        let step = if data.len() > 50_000 { data.len() / 40 } else { (data.len() / 150).max(1) };
        for cut in (0..data.len()).step_by(step) { let _ = open(name, &data[..cut]); }
        for _ in 0..if data.len() > 50_000 { 60 } else { 400 } { let mut d = data.clone(); for _ in 0..1 + rnd() % 6 { let i = rnd() % d.len(); d[i] = match rnd() % 4 { 0 => 0, 1 => 255, 2 => d[i].wrapping_add(1), _ => rnd() as u8 }; } let _ = open(name, &d); }
    }
}
fn open(name: &str, d: &[u8]) -> Result<(), String> { let p = read(name, d, &vec![])?; for q in &p.pieces { build(q, &p.mats, &p.images, 512, true); } Ok(()) }

#[test]
fn real_samples_open() {
    let Ok(d) = std::env::var("BUD_SAMPLES") else { return };
    let mut list: Vec<_> = std::fs::read_dir(d).unwrap().map(|f| f.unwrap().path()).collect(); list.sort();
    for f in list { let n = f.file_name().unwrap().to_string_lossy().into_owned(); let b = std::fs::read(&f).unwrap(); let t = std::time::Instant::now(); let mut s = Scene::default(); let o = s.objects.len();
        match s.import(&n, &b) { Ok(()) => println!("✔ {n}: {} قطعة، {} وجه، {} عظم، صور {}، {:.0}ms", s.objects.len() - o, s.objects[o..].iter().map(|o| o.mesh.tris.len()).sum::<usize>(), s.rig.bones.len(), s.objects[o..].iter().filter(|o| !o.mesh.paint.texture.is_empty()).count(), t.elapsed().as_secs_f32() * 1000.0), Err(e) => println!("✘ {n}: {e}") }
    }
}

/// ملفات طلعت من بلندر: كل قطعة لازم تكون بنفس مكانها بالمشهد الأصلي (بالنسبة للكل)
#[test]
fn places_match_blender() {
    let Ok(d) = std::env::var("BUD_SAMPLES") else { return };
    let truth: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{d}/../truth.json")).unwrap()).unwrap();
    for n in ["b.fbx", "z.fbx", "b.glb", "sep.zip", "b.usdc", "b.usda", "b.usdz", "obj.zip", "b.blend", "c.blend"] {
        let mut s = Scene::default(); let first = s.objects.len(); s.import(n, &std::fs::read(format!("{d}/{n}")).unwrap()).unwrap();
        let get = |k: &str| { let o = s.objects[first..].iter().find(|o| o.name.starts_with(k)).unwrap_or_else(|| panic!("{n}: {k} مفقود من {:?}", s.objects.iter().map(|o| o.name.clone()).collect::<Vec<_>>())); let (a, b) = o.mesh.bounds(); (a, b, o) };
        let real = |k: &str| { let v = |i: usize| [0, 2, 1].map(|c| truth[k][i][c].as_f64().unwrap() as f32); let (a, b) = (v(0), v(1)); ([a[0], a[1], -b[2]], [b[0], b[1], -a[2]]) };
        // المقياس من العمود، والباقي يتقاس عليه
        let (a, b) = real("Arm"); let (c, e, _) = get("Arm"); let k = (e[1] - c[1]) / (b[1] - a[1]); let t = [0, 1, 2].map(|i| c[i] - a[i] * k);
        for name in ["Box", "Ball", "Arm"] { let (a, b) = real(name); let (c, e, o) = get(name); for i in 0..3 { assert!((a[i] * k + t[i] - c[i]).abs() < 0.01 && (b[i] * k + t[i] - e[i]).abs() < 0.01, "{n}: {name} محور {i}: {c:?} {e:?} بدل {:?} {:?}", a.map(|v| v * k), b.map(|v| v * k)); }
            let vol: f32 = o.mesh.tris.iter().map(|t| { let [a, b, c] = t.map(|i| o.mesh.pos[i as usize]); crate::math::dot(a, crate::math::cross(b, c)) }).sum(); assert!(vol > 0.0, "{n}: {name} مقلوب"); }
        let (_, _, o) = get("Box"); println!("{n}: عظام {:?}، خامات {}، نسيج {}", s.rig.bones.iter().map(|b| (b.name.clone(), b.head, b.parent)).collect::<Vec<_>>(), o.mesh.paint.materials.len(), o.mesh.paint.texture.len());
    }
}
