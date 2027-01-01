//! صيغ إضافية: FBX ثنائي (قراءة وكتابة)، 3MF، USDA، وكاش الرؤوس MDD.
use crate::math::*;
use crate::mesh::Mesh;
use crate::scene::Scene;
use std::fmt::Write;

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg());
        }
    }
    !c
}

/// أرشيف zip بدون ضغط
pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let at = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let head = |sig: u32, out: &mut Vec<u8>| {
            out.extend(sig.to_le_bytes());
            if sig == 0x0201_4b50 {
                out.extend(20u16.to_le_bytes());
            }
            for v in [20u16, 0x0800, 0, 0, 0x21] {
                out.extend(v.to_le_bytes());
            }
            for v in [crc, size, size] {
                out.extend(v.to_le_bytes());
            }
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
        };
        head(0x0403_4b50, &mut out);
        out.extend(name.as_bytes());
        out.extend(*data);
        head(0x0201_4b50, &mut central);
        for v in [0u16, 0, 0] {
            central.extend(v.to_le_bytes());
        }
        central.extend(0u32.to_le_bytes());
        central.extend(at.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    for v in [0u16, 0, files.len() as u16, files.len() as u16] {
        out.extend(v.to_le_bytes());
    }
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// 3MF بالمليمتر (الوحدة الواحدة = ١٠ ملم) ومحور Z للأعلى للطباعة
pub fn to_3mf(meshes: &[(&str, &Mesh)]) -> Vec<u8> {
    let mut model = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<model unit=\"millimeter\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>");
    for (i, (_, m)) in meshes.iter().enumerate() {
        let _ = write!(model, "<object id=\"{}\" type=\"model\"><mesh><vertices>", i + 1);
        for p in &m.pos {
            let _ = write!(model, "<vertex x=\"{:.4}\" y=\"{:.4}\" z=\"{:.4}\"/>", p[0] * 10.0, -p[2] * 10.0, p[1] * 10.0);
        }
        model.push_str("</vertices><triangles>");
        for t in &m.tris {
            let _ = write!(model, "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>", t[0], t[1], t[2]);
        }
        model.push_str("</triangles></mesh></object>");
    }
    model.push_str("</resources><build>");
    for i in 0..meshes.len() {
        let _ = write!(model, "<item objectid=\"{}\"/>", i + 1);
    }
    model.push_str("</build></model>");
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>";
    let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>";
    zip(&[("[Content_Types].xml", types.as_bytes()), ("_rels/.rels", rels.as_bytes()), ("3D/3dmodel.model", model.as_bytes())])
}

/// USDA: مجسمات بألوانها، وحركة الرؤوس إذا موجود كاش
pub fn to_usda(s: &Scene) -> String {
    let mut o = String::from("#usda 1.0\n(\n    upAxis = \"Y\"\n    timeCodesPerSecond = 24\n    framesPerSecond = 24\n");
    let _ = write!(o, "    startTimeCode = 0\n    endTimeCode = {}\n)\n\ndef Xform \"Scene\"\n{{\n", s.stage.end);
    let points = |o: &mut String, p: &[V3]| {
        o.push('[');
        for (i, p) in p.iter().enumerate() {
            let _ = write!(o, "{}({}, {}, {})", if i > 0 { ", " } else { "" }, p[0], p[1], p[2]);
        }
        o.push(']');
    };
    for (i, obj) in s.objects.iter().enumerate().filter(|x| x.1.visible) {
        let m = &obj.mesh;
        let _ = write!(o, "    def Mesh \"mesh_{i}\"\n    {{\n        int[] faceVertexCounts = [{}]\n        int[] faceVertexIndices = [", vec!["3"; m.tris.len()].join(", "));
        let _ = write!(o, "{}]\n", m.tris.iter().flatten().map(u32::to_string).collect::<Vec<_>>().join(", "));
        o.push_str("        point3f[] points = ");
        points(&mut o, obj.posed.as_ref().filter(|p| p.0.len() == m.pos.len()).map_or(&m.pos, |p| &p.0));
        o.push('\n');
        if obj.cache.len() > 1 {
            o.push_str("        point3f[] points.timeSamples = {\n");
            for (f, frame) in obj.cache.iter().enumerate() {
                let _ = write!(o, "            {f}: ");
                points(&mut o, frame);
                o.push_str(",\n");
            }
            o.push_str("        }\n");
        }
        if !m.paint.colors.is_empty() {
            o.push_str("        color3f[] primvars:displayColor = ");
            points(&mut o, &m.paint.colors);
            o.push_str(" (\n            interpolation = \"vertex\"\n        )\n");
        }
        o.push_str("    }\n");
    }
    // اللقطات: قائمة المشاهد بأزمنتها وكاميراتها
    for (i, shot) in s.world.meta.shots.iter().enumerate() {
        let _ = write!(o, "    def Scope \"shot_{i}\"\n    {{\n        custom string name = \"{}\"\n        custom int start = {}\n        custom int end = {}\n        custom int camera = {}\n    }}\n", shot.name.replace('"', "'"), shot.start, shot.end, shot.camera);
    }
    o.push_str("}\n");
    o
}

fn list_after<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let at = text.find(key)? + key.len();
    let rest = &text[at..];
    let rest = &rest[rest.find('=')? + 1..];
    let open = rest.find('[')?;
    let close = rest.find(']')?;
    (close > open).then(|| &rest[open + 1..close])
}

fn numbers(s: &str) -> Vec<f32> {
    s.split(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c))).filter_map(|x| x.parse().ok()).filter(|v: &f32| v.is_finite()).collect()
}

/// يقرأ كل `def Mesh` بملف USDA نصي
pub fn from_usda(text: &str) -> Result<Vec<Mesh>, String> {
    if !text.starts_with("#usda") {
        return Err("بس USDA النصي مدعوم (مو الثنائي usdc/usdz)".into());
    }
    let mut out = Vec::new();
    for block in text.split("def Mesh").skip(1) {
        let (Some(counts), Some(index), Some(points)) = (list_after(block, "faceVertexCounts"), list_after(block, "faceVertexIndices"), list_after(block, "point3f[] points")) else { continue };
        let p = numbers(points);
        let pos: Vec<V3> = p.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        let index: Vec<u32> = numbers(index).into_iter().map(|v| v as u32).collect();
        let mut tris = Vec::new();
        let mut at = 0;
        for n in numbers(counts) {
            let n = n as usize;
            let Some(face) = index.get(at..at + n) else { break };
            for k in 1..n.saturating_sub(1) {
                tris.push([face[0], face[k], face[k + 1]]);
            }
            at += n;
        }
        if !tris.is_empty() && tris.iter().flatten().all(|&v| (v as usize) < pos.len()) {
            out.push(Mesh::new(pos, tris));
        }
    }
    if out.is_empty() { Err("ماكو مجسمات بالملف".into()) } else { Ok(out) }
}

/// كاش الرؤوس MDD (يفتحه بلندر بمعدل Mesh Cache) بدل Alembic
pub fn to_mdd(frames: &[Vec<V3>]) -> Vec<u8> {
    let points = frames.first().map_or(0, Vec::len);
    let mut o = Vec::new();
    o.extend((frames.len() as u32).to_be_bytes());
    o.extend((points as u32).to_be_bytes());
    for f in 0..frames.len() {
        o.extend((f as f32 / 24.0).to_be_bytes());
    }
    for frame in frames {
        for p in frame {
            for c in p {
                o.extend(c.to_be_bytes());
            }
        }
    }
    o
}

// ───── FBX الثنائي ─────

pub(crate) enum Prop {
    R(Vec<u8>),
    I(i32),
    L(i64),
    D(f64),
    S(String),
    Fa(Vec<f32>),
    Da(Vec<f64>),
    Ia(Vec<i32>),
    La(Vec<i64>),
}

pub(crate) struct Node {
    pub name: String,
    pub props: Vec<Prop>,
    pub kids: Vec<Node>,
}

fn node(name: &str, props: Vec<Prop>, kids: Vec<Node>) -> Node {
    Node { name: name.into(), props, kids }
}

fn write_node(out: &mut Vec<u8>, n: &Node) {
    let start = out.len();
    out.extend([0u8; 12]);
    out.push(n.name.len() as u8);
    out.extend(n.name.as_bytes());
    let props = out.len();
    for p in &n.props {
        match p {
            Prop::R(v) => {
                out.push(b'R');
                out.extend((v.len() as u32).to_le_bytes());
                out.extend(v);
            }
            Prop::I(v) => {
                out.push(b'I');
                out.extend(v.to_le_bytes());
            }
            Prop::L(v) => {
                out.push(b'L');
                out.extend(v.to_le_bytes());
            }
            Prop::D(v) => {
                out.push(b'D');
                out.extend(v.to_le_bytes());
            }
            Prop::S(v) => {
                out.push(b'S');
                out.extend((v.len() as u32).to_le_bytes());
                out.extend(v.as_bytes());
            }
            Prop::Fa(_) | Prop::Da(_) | Prop::Ia(_) | Prop::La(_) => {
                let (tag, count, bytes): (u8, usize, Vec<u8>) = match p {
                    Prop::Fa(v) => (b'f', v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
                    Prop::Da(v) => (b'd', v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
                    Prop::Ia(v) => (b'i', v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
                    Prop::La(v) => (b'l', v.len(), v.iter().flat_map(|x| x.to_le_bytes()).collect()),
                    _ => unreachable!(),
                };
                out.push(tag);
                out.extend((count as u32).to_le_bytes());
                out.extend(0u32.to_le_bytes());
                out.extend((bytes.len() as u32).to_le_bytes());
                out.extend(bytes);
            }
        }
    }
    let props_len = (out.len() - props) as u32;
    if !n.kids.is_empty() {
        for k in &n.kids {
            write_node(out, k);
        }
        out.extend([0u8; 13]);
    }
    let end = out.len() as u32;
    out[start..start + 4].copy_from_slice(&end.to_le_bytes());
    out[start + 4..start + 8].copy_from_slice(&(n.props.len() as u32).to_le_bytes());
    out[start + 8..start + 12].copy_from_slice(&props_len.to_le_bytes());
}

const TICK: i64 = 46_186_158_000;

/// FBX 7.4: المجسمات، وهيكل العظام وحركته وأوزان الربط
pub fn to_fbx(s: &Scene) -> Vec<u8> {
    let mut objects = Vec::new();
    let mut links = Vec::new();
    let link = |kind: &str, child: i64, parent: i64, field: Option<&str>| {
        let mut p = vec![Prop::S(kind.into()), Prop::L(child), Prop::L(parent)];
        if let Some(f) = field {
            p.push(Prop::S(f.into()));
        }
        node("C", p, Vec::new())
    };
    let p70 = |name: &str, v: V3| node("P", vec![Prop::S(name.into()), Prop::S(name.into()), Prop::S(String::new()), Prop::S("A".into()), Prop::D(v[0] as f64), Prop::D(v[1] as f64), Prop::D(v[2] as f64)], Vec::new());
    let model = |id: i64, name: &str, class: &str, t: V3, r: V3| node("Model", vec![Prop::L(id), Prop::S(format!("{name}\u{0}\u{1}Model")), Prop::S(class.into())], vec![
        node("Version", vec![Prop::I(232)], Vec::new()),
        node("Properties70", Vec::new(), vec![p70("Lcl Translation", t), p70("Lcl Rotation", r)]),
    ]);
    for (i, o) in s.objects.iter().enumerate().filter(|x| x.1.visible) {
        let (geo, id) = (1000 + i as i64, 2000 + i as i64);
        let m = &o.mesh;
        let mut index = Vec::with_capacity(m.tris.len() * 3);
        for t in &m.tris {
            index.extend([t[0] as i32, t[1] as i32, -(t[2] as i32) - 1]);
        }
        objects.push(node("Geometry", vec![Prop::L(geo), Prop::S(format!("{}\u{0}\u{1}Geometry", o.name)), Prop::S("Mesh".into())], vec![
            node("Vertices", vec![Prop::Da(m.pos.iter().flatten().map(|&v| v as f64).collect())], Vec::new()),
            node("PolygonVertexIndex", vec![Prop::Ia(index)], Vec::new()),
            node("GeometryVersion", vec![Prop::I(124)], Vec::new()),
        ]));
        objects.push(model(id, &o.name, "Mesh", [0.0; 3], [0.0; 3]));
        links.push(link("OO", geo, id, None));
        links.push(link("OO", id, 0, None));
    }
    // العظام: كل عظم نقطة تحت أبوه، بموقع رأسه
    let bones = &s.rig.bones;
    for (i, b) in bones.iter().enumerate() {
        let id = 5000 + i as i64;
        let origin = b.parent.map_or([0.0; 3], |p| bones[p].head);
        let at = sub(b.head, origin);
        objects.push(model(id, &b.name, "LimbNode", at, [0.0; 3]));
        links.push(link("OO", id, b.parent.map_or(0, |p| 5000 + p as i64), None));
    }
    if !bones.is_empty() && !s.rig.actions.is_empty() {
        let (stack, layer) = (9000i64, 9001i64);
        objects.push(node("AnimationStack", vec![Prop::L(stack), Prop::S("Take\u{0}\u{1}AnimStack".into()), Prop::S(String::new())], Vec::new()));
        objects.push(node("AnimationLayer", vec![Prop::L(layer), Prop::S("Base\u{0}\u{1}AnimLayer".into()), Prop::S(String::new())], Vec::new()));
        links.push(link("OO", layer, stack, None));
        // مصفوفة كل عظم بالعالم لكل إطار
        let mut world = s.rig.clone();
        let end = s.stage.end.min(1000);
        let mut frames = Vec::with_capacity(end as usize + 1);
        for f in 0..=end {
            if let Some(a) = world.actions.get(world.action) {
                for c in &a.channels {
                    if c.target.kind == 0 && c.target.prop < 9 {
                        if let (Some(v), Some(p)) = (a.value(c.target, f as f32, 0), world.pose.get_mut(c.target.id as usize)) {
                            p.set(c.target.prop, v);
                        }
                    }
                }
            }
            let mut probe = Scene::default();
            probe.rig = world.clone();
            let mats = probe.bone_matrices(&probe.rig.pose);
            let skin = crate::rig::Skin::new(&probe.rig.bones, &mats);
            frames.push(skin.mats);
        }
        let times: Vec<i64> = (0..=end as i64).map(|f| f * TICK / 24).collect();
        for (i, b) in bones.iter().enumerate() {
            let rest_at = sub(b.head, b.parent.map_or([0.0; 3], |p| bones[p].head));
            let mut t = vec![Vec::new(), Vec::new(), Vec::new()];
            let mut r = vec![Vec::new(), Vec::new(), Vec::new()];
            for m in &frames {
                let local = match b.parent {
                    Some(p) => m[p].inverse().mul(&m[i]),
                    None => m[i],
                };
                // انتقال رأس العظم بالنسبة لرأس أبوه
                let origin = b.parent.map_or([0.0; 3], |p| bones[p].head);
                let at = sub(local.point(b.head), origin);
                let e = local.euler();
                for k in 0..3 {
                    t[k].push(if b.parent.is_some() { at[k] } else { at[k] });
                    r[k].push(e[k].to_degrees());
                }
            }
            for (slot, (kind, values, base)) in [("T", t, rest_at), ("R", r, [0.0; 3])].into_iter().enumerate() {
                let curve_node = 10_000 + i as i64 * 10 + slot as i64 * 4;
                objects.push(node("AnimationCurveNode", vec![Prop::L(curve_node), Prop::S(format!("{kind}\u{0}\u{1}AnimCurveNode")), Prop::S(String::new())], Vec::new()));
                links.push(link("OO", curve_node, layer, None));
                links.push(link("OP", curve_node, 5000 + i as i64, Some(if slot == 0 { "Lcl Translation" } else { "Lcl Rotation" })));
                for (k, v) in values.into_iter().enumerate() {
                    let curve = curve_node + 1 + k as i64;
                    objects.push(node("AnimationCurve", vec![Prop::L(curve), Prop::S("\u{0}\u{1}AnimCurve".into()), Prop::S(String::new())], vec![
                        node("Default", vec![Prop::D(base[k] as f64)], Vec::new()),
                        node("KeyTime", vec![Prop::La(times.clone())], Vec::new()),
                        node("KeyValueFloat", vec![Prop::Fa(v)], Vec::new()),
                    ]));
                    links.push(link("OP", curve, curve_node, Some(["d|X", "d|Y", "d|Z"][k])));
                }
            }
        }
    }
    // أوزان الربط: Skin لكل مجسم وCluster لكل عظم إله مجموعة بنفس اسمه
    let matrix = |t: V3| Prop::Da(vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t[0] as f64, t[1] as f64, t[2] as f64, 1.0]);
    for (i, o) in s.objects.iter().enumerate().filter(|x| x.1.visible) {
        let n = o.mesh.pos.len();
        let bound: Vec<(usize, &[f32])> = o.deform.groups.iter().filter(|g| g.w.len() == n)
            .filter_map(|g| bones.iter().position(|b| b.name == g.name).map(|b| (b, g.w.as_slice()))).collect();
        if bound.is_empty() {
            continue;
        }
        let skin = 20_000 + i as i64;
        objects.push(node("Deformer", vec![Prop::L(skin), Prop::S("\u{0}\u{1}Deformer".into()), Prop::S("Skin".into())], vec![node("Version", vec![Prop::I(101)], Vec::new())]));
        links.push(link("OO", skin, 1000 + i as i64, None));
        for (b, w) in bound {
            let cluster = 30_000 + i as i64 * 1000 + b as i64;
            let index: Vec<i32> = (0..n).filter(|&v| w[v] > 1e-4).map(|v| v as i32).collect();
            let weights = index.iter().map(|&v| w[v as usize] as f64).collect();
            objects.push(node("Deformer", vec![Prop::L(cluster), Prop::S(format!("{}\u{0}\u{1}SubDeformer", bones[b].name)), Prop::S("Cluster".into())], vec![
                node("Version", vec![Prop::I(100)], Vec::new()),
                node("Indexes", vec![Prop::Ia(index)], Vec::new()),
                node("Weights", vec![Prop::Da(weights)], Vec::new()),
                node("Transform", vec![matrix(bones[b].head.map(|c| -c))], Vec::new()),
                node("TransformLink", vec![matrix(bones[b].head)], Vec::new()),
            ]));
            links.push(link("OO", cluster, skin, None));
            links.push(link("OO", 5000 + b as i64, cluster, None));
        }
    }
    let setting = |name: &str, v: i32| node("P", vec![Prop::S(name.into()), Prop::S("int".into()), Prop::S("Integer".into()), Prop::S(String::new()), Prop::I(v)], Vec::new());
    let roots = [
        node("FBXHeaderExtension", Vec::new(), vec![node("FBXVersion", vec![Prop::I(7400)], Vec::new())]),
        node("GlobalSettings", Vec::new(), vec![node("Version", vec![Prop::I(1000)], Vec::new()), node("Properties70", Vec::new(), vec![
            setting("UpAxis", 1), setting("UpAxisSign", 1), setting("FrontAxis", 2), setting("FrontAxisSign", 1), setting("CoordAxis", 0), setting("CoordAxisSign", 1),
            node("P", vec![Prop::S("UnitScaleFactor".into()), Prop::S("double".into()), Prop::S("Number".into()), Prop::S(String::new()), Prop::D(100.0)], Vec::new()),
        ])]),
        node("Objects", Vec::new(), objects),
        node("Connections", Vec::new(), links),
    ];
    let mut out = b"Kaydara FBX Binary  \x00\x1a\x00".to_vec();
    out.extend(7400u32.to_le_bytes());
    for n in &roots {
        write_node(&mut out, n);
    }
    out.extend([0u8; 13]);
    out
}

/// يقرأ عقد FBX الثنائي (مصفوفات مضغوطة أو لا)
pub(crate) fn read_nodes(data: &[u8], at: &mut usize, end: usize, wide: bool, depth: u32, budget: &mut usize) -> Option<Vec<Node>> {
    let mut out = Vec::new();
    let head = if wide { 25 } else { 13 };
    while *at + head <= end {
        let word = |at: &mut usize| -> Option<u64> {
            let n = if wide { 8 } else { 4 };
            let b = data.get(*at..*at + n)?;
            *at += n;
            Some(if wide { u64::from_le_bytes(b.try_into().ok()?) } else { u32::from_le_bytes(b.try_into().ok()?) as u64 })
        };
        let stop = word(at)? as usize;
        let count = word(at)? as usize;
        let _ = word(at)?;
        let len = *data.get(*at)? as usize;
        *at += 1;
        if stop == 0 {
            break;
        }
        if stop > data.len() || stop < *at || depth > 16 || count > 100_000 {
            return None;
        }
        let name = String::from_utf8_lossy(data.get(*at..*at + len)?).into_owned();
        *at += len;
        let mut props = Vec::new();
        for _ in 0..count {
            let tag = *data.get(*at)?;
            *at += 1;
            let mut take = |n: usize| -> Option<&[u8]> {
                let s = data.get(*at..at.checked_add(n)?)?;
                *at += n;
                Some(s)
            };
            let p = match tag {
                b'Y' => Prop::I(i16::from_le_bytes(take(2)?.try_into().ok()?) as i32),
                b'C' => Prop::I(take(1)?[0] as i32),
                b'I' => Prop::I(i32::from_le_bytes(take(4)?.try_into().ok()?)),
                b'F' => Prop::D(f32::from_le_bytes(take(4)?.try_into().ok()?) as f64),
                b'D' => Prop::D(f64::from_le_bytes(take(8)?.try_into().ok()?)),
                b'L' => Prop::L(i64::from_le_bytes(take(8)?.try_into().ok()?)),
                b'R' => {
                    let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
                    Prop::R(take(n)?.to_vec())
                }
                b'S' => {
                    let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
                    Prop::S(String::from_utf8_lossy(take(n)?).into_owned())
                }
                b'f' | b'd' | b'i' | b'l' | b'b' => {
                    let n = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
                    let zipped = u32::from_le_bytes(take(4)?.try_into().ok()?);
                    let size = u32::from_le_bytes(take(4)?.try_into().ok()?) as usize;
                    let width = match tag { b'd' | b'l' => 8, b'b' => 1, _ => 4 };
                    let bytes = n.checked_mul(width)?;
                    *budget = budget.checked_sub(bytes)?;
                    let raw = take(size)?;
                    let raw = if zipped == 1 { miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, bytes).ok()? } else { raw.to_vec() };
                    if raw.len() != bytes {
                        return None;
                    }
                    match tag {
                        b'f' => Prop::Fa(raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()),
                        b'd' => Prop::Da(raw.chunks_exact(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect()),
                        b'i' => Prop::Ia(raw.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap())).collect()),
                        b'l' => Prop::La(raw.chunks_exact(8).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()),
                        _ => Prop::Ia(raw.iter().map(|&b| b as i32).collect()),
                    }
                }
                _ => return None,
            };
            props.push(p);
        }
        let kids = if *at < stop { read_nodes(data, at, stop, wide, depth + 1, budget)? } else { Vec::new() };
        *at = stop;
        out.push(Node { name, props, kids });
    }
    Some(out)
}

/// مجسمات ملف FBX الثنائي (الشبكات فقط)
pub fn from_fbx(data: &[u8]) -> Result<Vec<Mesh>, String> {
    let bad = || "ملف FBX تالف".to_string();
    if !data.starts_with(b"Kaydara FBX Binary") || data.len() < 27 {
        return Err("بس FBX الثنائي مدعوم".into());
    }
    let version = u32::from_le_bytes(data[23..27].try_into().unwrap());
    let mut at = 27;
    let mut budget = 256 << 20;
    let roots = read_nodes(data, &mut at, data.len(), version >= 7500, 0, &mut budget).ok_or_else(bad)?;
    let mut out = Vec::new();
    for geo in roots.iter().filter(|n| n.name == "Objects").flat_map(|n| &n.kids).filter(|n| n.name == "Geometry") {
        let find = |name: &str| geo.kids.iter().find(|k| k.name == name).and_then(|k| k.props.first());
        let (Some(Prop::Da(v)), Some(Prop::Ia(index))) = (find("Vertices"), find("PolygonVertexIndex")) else { continue };
        let pos: Vec<V3> = v.chunks_exact(3).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect();
        let mut tris = Vec::new();
        let mut face: Vec<u32> = Vec::new();
        for &i in index {
            let last = i < 0;
            face.push(if last { (-i - 1) as u32 } else { i as u32 });
            if last {
                for k in 1..face.len().saturating_sub(1) {
                    tris.push([face[0], face[k], face[k + 1]]);
                }
                face.clear();
            }
        }
        if !tris.is_empty() && tris.iter().flatten().all(|&v| (v as usize) < pos.len()) && pos.iter().flatten().all(|c| c.is_finite()) {
            out.push(Mesh::new(pos, tris));
        }
    }
    if out.is_empty() { Err("ماكو مجسمات بالملف".into()) } else { Ok(out) }
}

/// هيكل وأوزان ملف FBX: العظام (اسم، رأس، أب) ولكل مجسم مجموعات أوزانه بترتيب from_fbx
#[allow(clippy::type_complexity)]
pub fn fbx_rig(data: &[u8]) -> Option<(Vec<(String, V3, Option<usize>)>, Vec<Vec<(String, Vec<f32>)>>)> {
    if !data.starts_with(b"Kaydara FBX Binary") || data.len() < 27 {
        return None;
    }
    let version = u32::from_le_bytes(data[23..27].try_into().ok()?);
    let (mut at, mut budget) = (27, 256usize << 20);
    let roots = read_nodes(data, &mut at, data.len(), version >= 7500, 0, &mut budget)?;
    let id = |n: &Node| match n.props.first() { Some(Prop::L(v)) => *v, _ => 0 };
    let text = |n: &Node, i: usize| match n.props.get(i) { Some(Prop::S(v)) => v.split('\u{0}').next().unwrap_or("").to_string(), _ => String::new() };
    let objects: Vec<&Node> = roots.iter().filter(|n| n.name == "Objects").flat_map(|n| &n.kids).collect();
    let links: Vec<(i64, i64)> = roots.iter().filter(|n| n.name == "Connections").flat_map(|n| &n.kids)
        .filter_map(|c| match (c.props.get(1), c.props.get(2)) { (Some(Prop::L(a)), Some(Prop::L(b))) => Some((*a, *b)), _ => None }).collect();
    let limbs: Vec<&&Node> = objects.iter().filter(|n| n.name == "Model" && text(n, 2) == "LimbNode").take(512).collect();
    if limbs.is_empty() {
        return None;
    }
    let local: Vec<V3> = limbs.iter().map(|m| {
        m.kids.iter().filter(|k| k.name == "Properties70").flat_map(|k| &k.kids).find(|p| text(p, 0) == "Lcl Translation").map_or([0.0; 3], |p| {
            [4, 5, 6].map(|i| match p.props.get(i) { Some(Prop::D(v)) => *v as f32, _ => 0.0 })
        })
    }).collect();
    let parent: Vec<Option<usize>> = limbs.iter().map(|m| {
        links.iter().filter(|l| l.0 == id(m)).find_map(|l| limbs.iter().position(|x| id(x) == l.1))
    }).collect();
    let head = |mut i: usize| {
        let mut p = local[i];
        for _ in 0..limbs.len() {
            let Some(up) = parent[i] else { break };
            i = up;
            p = crate::math::add(p, local[i]);
        }
        p
    };
    let bones = (0..limbs.len()).map(|i| (text(limbs[i], 1), head(i), parent[i])).collect();
    let mut weights = Vec::new();
    for geo in objects.iter().filter(|n| n.name == "Geometry") {
        let count = match geo.kids.iter().find(|k| k.name == "Vertices").and_then(|k| k.props.first()) { Some(Prop::Da(v)) => v.len() / 3, _ => continue };
        let mut groups = Vec::new();
        for skin in links.iter().filter(|l| l.1 == id(geo)).map(|l| l.0) {
            for cluster in objects.iter().filter(|n| n.name == "Deformer" && links.contains(&(id(n), skin))) {
                let find = |name: &str| cluster.kids.iter().find(|k| k.name == name).and_then(|k| k.props.first());
                let (Some(Prop::Ia(index)), Some(Prop::Da(w))) = (find("Indexes"), find("Weights")) else { continue };
                let bone = limbs.iter().find(|m| links.contains(&(id(m), id(cluster)))).map(|m| text(m, 1)).unwrap_or_else(|| text(cluster, 1));
                let mut full = vec![0.0; count];
                for (&v, &x) in index.iter().zip(w) {
                    if let Some(slot) = full.get_mut(v as usize) {
                        *slot = x as f32;
                    }
                }
                groups.push((bone, full));
            }
        }
        weights.push(groups);
    }
    Some((bones, weights))
}

/// USDZ: أرشيف بدون ضغط وكل ملف داخله يبدي على حد 64 بايت
pub fn usdz(usda: &[u8]) -> Vec<u8> {
    let name = b"scene.usda";
    let extra = (64 - (30 + name.len() + 4) % 64) % 64 + 4;
    let (crc, size) = (crc32(usda), usda.len() as u32);
    let mut out = Vec::new();
    let fields = |out: &mut Vec<u8>| {
        for v in [20u16, 0, 0, 0, 0x21] {
            out.extend(v.to_le_bytes());
        }
        for v in [crc, size, size] {
            out.extend(v.to_le_bytes());
        }
        out.extend((name.len() as u16).to_le_bytes());
    };
    out.extend(0x0403_4b50u32.to_le_bytes());
    fields(&mut out);
    out.extend((extra as u16).to_le_bytes());
    out.extend(name);
    out.extend(0x1986u16.to_le_bytes());
    out.extend((extra as u16 - 4).to_le_bytes());
    out.resize(out.len() + extra - 4, 0);
    out.extend(usda);
    let start = out.len() as u32;
    out.extend(0x0201_4b50u32.to_le_bytes());
    out.extend(20u16.to_le_bytes());
    fields(&mut out);
    for v in [0u16, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(name);
    let central = out.len() as u32 - start;
    out.extend(0x0605_4b50u32.to_le_bytes());
    for v in [0u16, 0, 1, 1] {
        out.extend(v.to_le_bytes());
    }
    out.extend(central.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}
