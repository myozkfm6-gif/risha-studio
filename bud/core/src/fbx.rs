//! قارئ FBX كامل: ثنائي ونصي، بأماكن القطع وأسمائها وخاماتها وصورها (حتى المدموجة) وعظامها وأوزانها.
use crate::formats::{read_nodes, Node, Prop};
use crate::math::*;
use crate::readers::*;
use std::collections::HashMap;

/// FBX النصي لنفس شجرة الثنائي
fn ascii(text: &str) -> Option<Vec<Node>> {
    let b = text.as_bytes();
    fn nodes(b: &[u8], i: &mut usize, d: usize) -> Option<Vec<Node>> {
        let mut out = vec![];
        loop {
            while *i < b.len() && (b[*i].is_ascii_whitespace() || b[*i] == b',') { *i += 1; }
            if *i >= b.len() { return Some(out); }
            if b[*i] == b';' { while *i < b.len() && b[*i] != b'\n' { *i += 1; } continue; }
            if b[*i] == b'}' { *i += 1; return Some(out); }
            let s = *i; while *i < b.len() && b[*i] != b':' && b[*i] != b'\n' { *i += 1; }
            if b.get(*i) != Some(&b':') { continue; }
            let name = String::from_utf8_lossy(b.get(s..*i).unwrap_or(&[])).trim().to_string(); *i += 1;
            let (mut props, mut kids, mut list) = (vec![], vec![], Vec::<f64>::new()); let mut array = false; let mut comma = false;
            loop {
                while *i < b.len() && b[*i].is_ascii_whitespace() && b[*i] != b'\n' { *i += 1; }
                match b.get(*i) {
                    None => break,
                    // القائمة القديمة تكمل بالسطر الجاي إذا انتهت أو بدت بفارزة
                    Some(b'\n') => { let mut k = *i; while k < b.len() && b[k].is_ascii_whitespace() { k += 1; } if comma || b.get(k) == Some(&b',') { *i = k; } else { break; } }
                    Some(b',') => { comma = true; *i += 1; }
                    Some(b'"') => { let s = *i + 1; *i = s; while *i < b.len() && b[*i] != b'"' { *i += 1; } props.push(Prop::S(String::from_utf8_lossy(b.get(s..*i).unwrap_or(&[])).replace("&quot;", "\""))); *i += 1; comma = false; }
                    Some(b'*') => { array = true; while *i < b.len() && b[*i] != b'{' { *i += 1; } }
                    Some(b'{') => { *i += 1; if d > 64 { return None; } if array { while *i < b.len() && b[*i] != b':' { *i += 1; } *i += 1; let s = *i; while *i < b.len() && b[*i] != b'}' { *i += 1; } list = String::from_utf8_lossy(b.get(s..*i).unwrap_or(&[])).split(|c: char| c == ',' || c.is_whitespace()).filter_map(|v| v.parse().ok()).collect(); *i += 1; } else { kids = nodes(b, i, d + 1)?; } break; }
                    Some(b'}') => break,
                    Some(_) => { let s = *i; while *i < b.len() && !b[*i].is_ascii_whitespace() && b[*i] != b',' && b[*i] != b'}' && b[*i] != b'{' { *i += 1; } let t = String::from_utf8_lossy(b.get(s..*i).unwrap_or(&[])); props.push(match (t.parse::<i64>(), t.parse::<f64>()) { (Ok(v), _) => Prop::L(v), (_, Ok(v)) => Prop::D(v), _ => Prop::S(t.into_owned()) }); comma = false; }
                }
            }
            if array || props.len() > 24 { if !array { list = props.iter().filter_map(num).collect(); } props = vec![Prop::Da(list)]; }
            out.push(Node { name, props, kids });
        }
    }
    nodes(b, &mut 0, 0)
}
fn num(p: &Prop) -> Option<f64> { Some(match p { Prop::I(v) => *v as f64, Prop::L(v) => *v as f64, Prop::D(v) => *v, _ => return None }) }
fn list(n: &Node, k: &str) -> Vec<f64> {
    let Some(x) = n.kids.iter().find(|x| x.name == k) else { return vec![] };
    match x.props.first() { Some(Prop::Da(v)) => v.clone(), Some(Prop::Fa(v)) => v.iter().map(|v| *v as f64).collect(), Some(Prop::Ia(v)) => v.iter().map(|v| *v as f64).collect(), Some(Prop::La(v)) => v.iter().map(|v| *v as f64).collect(), _ => x.props.iter().filter_map(num).collect() }
}
fn word(n: &Node, k: &str) -> String { n.kids.iter().find(|x| x.name == k).map_or(String::new(), |x| text(x, 0)) }
fn text(n: &Node, i: usize) -> String { match n.props.get(i) { Some(Prop::S(v)) => { let v = v.split('\u{0}').next().unwrap_or(""); v.rsplit("::").next().unwrap_or(v).to_string() } _ => String::new() } }
/// رقم العنصر بالحديث، واسمه بالقديم (FBX 6)
fn id(p: Option<&Prop>) -> String { match p { Some(Prop::S(s)) => s.clone(), Some(p) => num(p).map_or(String::new(), |v| format!("{v}")), None => String::new() } }
fn prop(n: &Node, name: &str) -> Option<Vec<f32>> {
    n.kids.iter().filter(|k| k.name.starts_with("Properties")).flat_map(|k| &k.kids).find(|p| text(p, 0) == name).map(|p| p.props.iter().skip(1).filter_map(num).map(|v| v as f32).collect())
}
fn vec(n: &Node, name: &str) -> Option<V3> { prop(n, name).filter(|v| v.len() >= 3).map(|v| { let v = &v[v.len() - 3..]; [v[0], v[1], v[2]] }) }
fn euler(r: V3, order: i32) -> M {
    let m = [spin([1.0, 0.0, 0.0], r[0].to_radians()), spin([0.0, 1.0, 0.0], r[1].to_radians()), spin([0.0, 0.0, 1.0], r[2].to_radians())];
    let o = match order { 1 => [0, 2, 1], 2 => [1, 2, 0], 3 => [1, 0, 2], 4 => [2, 0, 1], 5 => [2, 1, 0], _ => [0, 1, 2] };
    mm(&m[o[2]], &mm(&m[o[1]], &m[o[0]]))
}
fn turn_back(m: &M) -> M { let mut o = ONE; for i in 0..3 { for j in 0..3 { o[i][j] = m[j][i]; } } o }
fn local(n: &Node) -> M {
    let v = |k: &str| vec(n, k).unwrap_or([0.0; 3]);
    let order = prop(n, "RotationOrder").and_then(|v| v.last().copied()).unwrap_or(0.0) as i32;
    let (rp, sp) = (v("RotationPivot"), v("ScalingPivot"));
    let chain = [shift(v("Lcl Translation")), shift(v("RotationOffset")), shift(rp), euler(v("PreRotation"), 0), euler(v("Lcl Rotation"), order), turn_back(&euler(v("PostRotation"), 0)), shift(mul(rp, -1.0)), shift(v("ScalingOffset")), shift(sp), scale(vec(n, "Lcl Scaling").unwrap_or([1.0; 3])), shift(mul(sp, -1.0))];
    chain.iter().fold(ONE, |a, b| mm(&a, b))
}

pub fn read(data: &[u8], files: &Files) -> Result<Pack, String> {
    let bad = || "ملف FBX تالف".to_string();
    let roots = if data.starts_with(b"Kaydara FBX Binary") {
        let version = u32::from_le_bytes(data.get(23..27).ok_or_else(bad)?.try_into().unwrap());
        let (mut at, mut budget) = (27, 768usize << 20);
        read_nodes(data, &mut at, data.len(), version >= 7500, 0, &mut budget).ok_or_else(bad)?
    } else { ascii(&String::from_utf8_lossy(data)).ok_or_else(bad)? };
    let objects: Vec<&Node> = roots.iter().filter(|n| n.name == "Objects").flat_map(|n| &n.kids).collect();
    let objects = &objects[..];
    let ids: Vec<String> = objects.iter().map(|n| id(n.props.first())).collect();
    let index: HashMap<&str, usize> = ids.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    // (ابن، أب، اسم الخاصية)
    let links: Vec<(usize, usize, String)> = roots.iter().filter(|n| n.name == "Connections").flat_map(|n| &n.kids).filter_map(|c| Some((*index.get(id(c.props.get(1)).as_str())?, *index.get(id(c.props.get(2)).as_str())?, text(c, 3)))).collect();
    let (mut up, mut down): (HashMap<usize, Vec<usize>>, HashMap<usize, Vec<usize>>) = Default::default();
    for (a, b, _) in &links { up.entry(*a).or_default().push(*b); down.entry(*b).or_default().push(*a); }
    let kids = &|i: usize, kind: &'static str| down.get(&i).into_iter().flatten().copied().filter(move |&k| objects[k].name == kind).collect::<Vec<_>>();
    let kind = |i: usize| text(objects[i], if objects[i].props.len() > 2 { 2 } else { 1 });
    let label = |i: usize| text(objects[i], if objects[i].props.len() > 2 { 1 } else { 0 });
    let world = |i: usize| { let mut m = local(objects[i]); let (mut at, mut d) = (i, 0); while let (Some(p), true) = (up.get(&at).and_then(|u| u.iter().copied().find(|&p| objects[p].name == "Model")), d < 256) { m = mm(&local(objects[p]), &m); at = p; d += 1; } m };
    let axis = roots.iter().find(|n| n.name == "GlobalSettings").and_then(|g| prop(g, "UpAxis")).and_then(|v| v.last().copied()).unwrap_or(1.0);
    let turn = if axis == 2.0 { Z_UP } else { ONE };
    let mut pack = Pack::default();
    // الصور والخامات
    let mut mat_of: HashMap<usize, u32> = HashMap::new(); let mut pics: HashMap<usize, Option<usize>> = HashMap::new();
    for (i, n) in objects.iter().enumerate().filter(|x| x.1.name == "Material") {
        let c = vec(n, "DiffuseColor").or_else(|| vec(n, "Diffuse")).unwrap_or([0.8; 3]); let mut m = Mat::new(&label(i), c);
        m.glow = vec(n, "EmissiveColor").map_or([0.0; 3], |e| mul(e, prop(n, "EmissiveFactor").and_then(|v| v.last().copied()).unwrap_or(1.0)));
        if let Some(s) = prop(n, "ShininessExponent").or_else(|| prop(n, "Shininess")).and_then(|v| v.last().copied()) { m.rough = (1.0 - (s / 100.0).clamp(0.0, 1.0).sqrt()).clamp(0.1, 0.9); }
        let o = prop(n, "Opacity").and_then(|v| v.last().copied()).unwrap_or(1.0); if o > 0.05 { m.alpha = o; }
        let t = links.iter().filter(|l| l.1 == i && objects[l.0].name == "Texture").min_by_key(|l| !(l.2.contains("Diffuse") || l.2.contains("BaseColor") || l.2.contains("base_color") || l.2.contains("baseColor"))).filter(|l| !["Normal", "Bump", "Specular", "Shininess", "Transparen", "Reflection"].iter().any(|k| l.2.contains(k)));
        if let Some(t) = t.map(|l| l.0) {
            m.image = *pics.entry(t).or_insert_with(|| {
                let videos = kids(t, "Video");
                let raw = videos.iter().find_map(|&v| objects[v].kids.iter().find(|k| k.name == "Content").and_then(|k| match k.props.first() { Some(Prop::R(b)) if b.len() > 16 => Some(b.clone()), _ => None }));
                let img = raw.and_then(|b| decode_image(&b)).or_else(|| [word(objects[t], "RelativeFilename"), word(objects[t], "FileName"), word(objects[t], "Filename")].into_iter().chain(videos.iter().map(|&v| word(objects[v], "RelativeFilename"))).filter(|s| !s.is_empty()).find_map(|f| decode_image(beside(files, &f)?)));
                img.map(|im| { pack.images.push(im); pack.images.len() - 1 })
            });
            if m.image.is_some() { m.color = [1.0; 3]; }
        }
        mat_of.insert(i, pack.mats.len() as u32); pack.mats.push(m);
    }
    // العظام: كل LimbNode وكل عقدة مربوطة بجلد
    let clusters: Vec<usize> = (0..objects.len()).filter(|&i| objects[i].name == "Deformer" && kind(i) == "Cluster").collect();
    let mut rest: HashMap<usize, M> = HashMap::new();
    for &c in &clusters { let t: Vec<f32> = list(objects[c], "TransformLink").iter().map(|v| *v as f32).collect(); for b in kids(c, "Model") { let m = if t.len() >= 16 { let mut m = ONE; for i in 0..3 { for j in 0..4 { m[i][j] = t[j * 4 + i]; } } m } else { world(b) }; rest.entry(b).or_insert(m); } }
    let limbs: Vec<usize> = (0..objects.len()).filter(|&i| objects[i].name == "Model" && (rest.contains_key(&i) || ["LimbNode", "Limb"].contains(&kind(i).as_str()))).take(1024).collect();
    for &b in &limbs {
        let m = mm(&turn, &rest.get(&b).copied().unwrap_or_else(|| world(b))); let (mut at, mut d, mut parent) = (b, 0, None);
        while let (Some(p), true) = (up.get(&at).and_then(|u| u.iter().copied().find(|&p| objects[p].name == "Model")), d < 256) { if let Some(k) = limbs.iter().position(|&x| x == p) { parent = Some(k); break; } at = p; d += 1; }
        pack.bones.push((label(b), [m[0][3], m[1][3], m[2][3]], parent));
    }
    for (g, geo) in objects.iter().enumerate().filter(|x| (x.1.name == "Geometry" || x.1.name == "Model") && x.1.kids.iter().any(|k| k.name == "PolygonVertexIndex")) {
        let models: Vec<usize> = if geo.name == "Model" { vec![g] } else { up.get(&g).into_iter().flatten().copied().filter(|&m| objects[m].name == "Model").collect() };
        let pos: Vec<V3> = list(geo, "Vertices").chunks_exact(3).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).collect(); let corner = list(geo, "PolygonVertexIndex");
        let layer = |k: &str| geo.kids.iter().find(|x| x.name == k);
        // لكل زاوية: رقم القيمة بالطبقة
        let pick = |l: &Node, ix: &str| { let map = word(l, "MappingInformationType"); let ids = list(l, ix); move |c: usize, v: usize, f: usize| -> usize { let i = match map.as_str() { "ByPolygonVertex" => c, "ByPolygon" => f, "AllSame" => 0, _ => v }; if ids.is_empty() { i } else { ids.get(i).map_or(usize::MAX, |x| *x as usize) } } };
        let uv = layer("LayerElementUV").map(|l| (list(l, "UV"), pick(l, "UVIndex"))); let tint = layer("LayerElementColor").map(|l| (list(l, "Colors"), pick(l, "ColorIndex"))); let mats = layer("LayerElementMaterial").map(|l| (list(l, "Materials"), word(l, "MappingInformationType")));
        for &model in if models.is_empty() { &[usize::MAX][..] } else { &models } {
            let own: Vec<u32> = if model == usize::MAX { vec![] } else { links.iter().filter(|l| l.1 == model).filter_map(|l| mat_of.get(&l.0).copied()).collect() };
            let name = if model == usize::MAX { label(g) } else { label(model) }; let mut p = Piece { name: if name.is_empty() { "مستورد".into() } else { name }, pos: pos.clone(), ..Default::default() };
            if tint.is_some() { p.color = vec![[1.0; 3]; pos.len()]; }
            let (mut face, mut st, mut f) = (vec![], vec![], 0);
            for (c, v) in corner.iter().enumerate() {
                let last = *v < 0.0; let v = if last { (-v - 1.0) as usize } else { *v as usize }; if v >= pos.len() { return Err(bad()); } face.push(v as u32);
                if let Some((u, at)) = &uv { let k = at(c, v, f).saturating_mul(2); if let Some(u) = u.get(k..k.saturating_add(2)) { st.push([u[0] as f32, u[1] as f32]); } }
                if let Some((u, at)) = &tint { let k = at(c, v, f).saturating_mul(4); if let Some(u) = u.get(k..k.saturating_add(4)) { p.color[v] = [u[0] as f32, u[1] as f32, u[2] as f32]; } }
                if last { let m = mats.as_ref().map_or(0, |(m, map)| m.get(if map == "AllSame" { 0 } else { f }).map_or(0, |x| *x as usize)); p.face(&face, &st, own.get(m).or(own.first()).copied()); face.clear(); st.clear(); f += 1; }
            }
            let skins: Vec<usize> = kids(g, "Deformer").into_iter().filter(|&d| kind(d) == "Skin").collect();
            for s in skins { for c in kids(s, "Deformer") { let Some(b) = kids(c, "Model").first().copied() else { continue }; let (ix, w) = (list(objects[c], "Indexes"), list(objects[c], "Weights")); if ix.is_empty() { continue; } let mut full = vec![0.0; pos.len()]; for (i, w) in ix.iter().zip(&w) { if let Some(x) = full.get_mut(*i as usize) { *x = *w as f32; } } p.groups.push((label(b), full)); } }
            if model != usize::MAX { let n = objects[model]; let geo = mm(&mm(&shift(vec(n, "GeometricTranslation").unwrap_or([0.0; 3])), &euler(vec(n, "GeometricRotation").unwrap_or([0.0; 3]), 0)), &scale(vec(n, "GeometricScaling").unwrap_or([1.0; 3]))); p.place(&mm(&turn, &mm(&world(model), &geo))); }
            pack.pieces.push(p);
        }
    }
    if pack.pieces.is_empty() { return Err("ماكو مجسمات بالملف".into()); }
    Ok(pack)
}
