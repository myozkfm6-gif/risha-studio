//! تصدير glTF ثنائي (‎.glb): رسم الإطار الأول كشبكات مسطحة بألوانها، مربوطة بعظام ريشة،
//! وحركة العظام مأخوذة إطاراً بإطار. يفتح ببلندر ومحركات الألعاب.
use crate::exchange::Exported;
use crate::geom::Affine;
use crate::model::*;
use crate::stroke;
use serde_json::{json, Value};

const UNIT: f32 = 0.01;

/// تقطيع مضلع لمثلثات (قص الآذان).
pub fn triangulate(pts: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 { return vec![]; }
    let area = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let total: f32 = (0..n).map(|i| pts[i].0 * pts[(i + 1) % n].1 - pts[(i + 1) % n].0 * pts[i].1).sum();
    let sign = if total >= 0.0 { 1.0 } else { -1.0 };
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = vec![];
    let mut guard = 0;
    let mut i = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let (a, b, c) = (idx[(i + m - 1) % m], idx[i % m], idx[(i + 1) % m]);
        let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
        let turn = area(pa, pb, pc) * sign;
        let inside = turn > 0.0 && idx.iter().any(|&k| k != a && k != b && k != c && {
            let p = pts[k];
            p != pa && p != pb && p != pc && area(pa, pb, p) * sign >= 0.0 && area(pb, pc, p) * sign >= 0.0 && area(pc, pa, p) * sign >= 0.0
        });
        // أذن صالحة، أو قطعة مسطحة، أو علگنا (مضلع متقاطع) فنقص بالقوة
        if (turn >= 0.0 && !inside) || guard > n * 4 {
            if turn.abs() > 1e-6 { out.push([a, b, c]); }
            idx.remove(i % m);
        } else {
            i += 1;
        }
        i %= idx.len();
    }
    if idx.len() == 3 { out.push([idx[0], idx[1], idx[2]]); }
    out
}

struct Bin { data: Vec<u8>, views: Vec<Value>, accessors: Vec<Value> }

impl Bin {
    fn push(&mut self, bytes: &[u8], kind: &str, comp: u32, count: usize, target: Option<u32>) -> usize {
        while self.data.len() % 4 != 0 { self.data.push(0); }
        let mut view = json!({"buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()});
        if let Some(t) = target { view["target"] = json!(t); }
        self.data.extend_from_slice(bytes);
        self.views.push(view);
        self.accessors.push(json!({"bufferView": self.views.len() - 1, "componentType": comp, "count": count, "type": kind}));
        self.accessors.len() - 1
    }
    fn floats(&mut self, v: &[f32], kind: &str, per: usize, target: Option<u32>, bounds: bool) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
        let a = self.push(&bytes, kind, 5126, v.len() / per, target);
        if bounds {
            let (mut lo, mut hi) = (vec![f32::MAX; per], vec![f32::MIN; per]);
            for c in v.chunks(per) { for (k, x) in c.iter().enumerate() { lo[k] = lo[k].min(*x); hi[k] = hi[k].max(*x); } }
            self.accessors[a]["min"] = json!(lo);
            self.accessors[a]["max"] = json!(hi);
        }
        a
    }
}

fn linear(c: u32) -> f32 { let c = c as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }

pub fn export(doc: &Document, mut progress: impl FnMut(f32)) -> Result<Exported, String> {
    let (hw, hh) = (doc.width as f32 / 2.0, doc.height as f32 / 2.0);
    let nb = doc.bones.len();
    // المفصل 0 ثابت (للرسم الي ما مربوط)، وبعده العظام بترتيبها
    let (mut pos, mut col, mut joints, mut weights, mut index) = (vec![], vec![], vec![], vec![], Vec::<u32>::new());
    let mut images = false;
    let mut depth = 0;
    for l in &doc.layers {
        if !l.visible { continue; }
        if l.kind != LayerKind::Draw { images = true; continue; }
        let src = crate::render::cell_source(doc, l);
        let Some(ci) = Document::cell_index_at(src, 0) else { continue };
        for s in &src.cells[ci].strokes {
            if s.points.is_empty() { continue; }
            let raw: Vec<(f32, f32, f32)> = s.points.iter().map(|p| (p.x, p.y, p.p)).collect();
            let weight_of = |k: usize| -> Vec<(usize, f32)> {
                let from_skin = s.skin.as_ref().and_then(|v| v.get(k)).map(|w| w.pairs()).unwrap_or_default();
                let list: Vec<(usize, f32)> = from_skin.into_iter().filter_map(|(b, w)| doc.bone_index(b).map(|i| (i + 1, w))).filter(|x| x.1 > 0.001).collect();
                if !list.is_empty() { return list; }
                vec![(l.bone.and_then(|b| doc.bone_index(b)).map_or(0, |i| i + 1), 1.0)]
            };
            let mut polys: Vec<(Vec<(f32, f32)>, u32)> = vec![];
            if let Some(fill) = s.fill { polys.push((raw.iter().map(|p| (p.0, p.1)).collect(), fill)); }
            if s.width > 0.05 {
                let mut line = raw.clone();
                if s.closed && line.len() > 2 { line.push(line[0]); }
                polys.push((stroke::outline_caps(s.brush, s.width, &line, &[], s.flat_caps), s.color));
            }
            for (poly, color) in polys {
                let tris = triangulate(&poly);
                if tris.is_empty() { continue; }
                let base = (pos.len() / 3) as u32;
                depth += 1;
                let z = depth as f32 * 0.0005;
                for &(x, y) in &poly {
                    pos.extend_from_slice(&[(x - hw) * UNIT, (hh - y) * UNIT, z]);
                    let a = ((color >> 24) & 255) as f32 / 255.0 * l.opacity * s.opacity;
                    col.extend_from_slice(&[linear((color >> 16) & 255), linear((color >> 8) & 255), linear(color & 255), a]);
                    // الوزن من أقرب نقطة بالخط
                    let near = (0..raw.len()).min_by(|&i, &j| (raw[i].0 - x).hypot(raw[i].1 - y).total_cmp(&(raw[j].0 - x).hypot(raw[j].1 - y))).unwrap_or(0);
                    let mut w = weight_of(near);
                    w.sort_by(|a, b| b.1.total_cmp(&a.1));
                    w.truncate(4);
                    let total: f32 = w.iter().map(|x| x.1).sum();
                    for k in 0..4 {
                        let (j, v) = w.get(k).copied().unwrap_or((0, 0.0));
                        joints.push(j as u16);
                        weights.push(v / total.max(1e-6));
                    }
                }
                index.extend(tris.into_iter().flatten().map(|i| base + i as u32));
            }
        }
    }
    if index.is_empty() { return Err("ماكو رسم متجه بالإطار الأول حتى يتصدر".into()); }
    progress(0.4);

    let mut bin = Bin { data: vec![], views: vec![], accessors: vec![] };
    let a_pos = bin.floats(&pos, "VEC3", 3, Some(34962), true);
    let a_col = bin.floats(&col, "VEC4", 4, Some(34962), false);
    let j: Vec<u8> = joints.iter().flat_map(|x: &u16| x.to_le_bytes()).collect();
    let a_joint = bin.push(&j, "VEC4", 5123, joints.len() / 4, Some(34962));
    let a_weight = bin.floats(&weights, "VEC4", 4, Some(34962), false);
    let ib: Vec<u8> = index.iter().flat_map(|x| x.to_le_bytes()).collect();
    let a_index = bin.push(&ib, "SCALAR", 5125, index.len(), Some(34963));

    // العقد: 0 الشبكة، 1 الأصل، 2.. العظام
    let flipped = |m: Affine| Affine { a: m.a, b: -m.b, c: -m.c, d: m.d, tx: (m.tx - hw) * UNIT, ty: (hh - m.ty) * UNIT };
    let rest = crate::rig::world(doc, &crate::anim::Pose::rest(doc).locals);
    let mut ibm = vec![1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    for m in &rest {
        // مصفوفة الراحة بوحدات glTF: المواقع بعد التصغير، والدوران والحجم نفسهم
        let inv = flipped(*m).invert().unwrap_or(Affine::IDENTITY);
        ibm.extend_from_slice(&[inv.a, inv.b, 0.0, 0.0, inv.c, inv.d, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, inv.tx, inv.ty, 0.0, 1.0]);
    }
    let a_ibm = bin.floats(&ibm, "MAT4", 16, None, false);

    let quat = |r: f32| [0.0, 0.0, (-r * 0.5).sin(), (-r * 0.5).cos()];
    let trs = |local: &crate::anim::Local, root: bool| {
        let t = if root { [(local.x - hw) * UNIT, (hh - local.y) * UNIT, 0.0] } else { [local.x * UNIT, -local.y * UNIT, 0.0] };
        (t, quat(local.rot), [local.sx, local.sy, 1.0])
    };
    let is_root = |i: usize| doc.bones[i].parent.and_then(|p| doc.bone_index(p)).is_none();
    let mut nodes = vec![json!({"name": "الرسم", "mesh": 0, "skin": 0}), json!({"name": "الأصل"})];
    let mut top = vec![];
    for (i, b) in doc.bones.iter().enumerate() {
        let (t, q, s) = trs(&crate::anim::Local::rest(b), is_root(i));
        let mut node = json!({"name": b.name, "translation": t, "rotation": q, "scale": s});
        let kids: Vec<usize> = doc.bones.iter().enumerate().filter(|(_, c)| c.parent == Some(b.id)).map(|(k, _)| k + 2).collect();
        if !kids.is_empty() { node["children"] = json!(kids); }
        if is_root(i) { top.push(i + 2); }
        nodes.push(node);
    }
    if !top.is_empty() { nodes[1]["children"] = json!(top); }

    let mut animations = vec![];
    let frames = doc.frames.max(1).min(3600);
    if nb > 0 && frames > 1 {
        let times: Vec<f32> = (0..frames).map(|f| f as f32 / doc.fps.max(1) as f32).collect();
        let a_time = bin.floats(&times, "SCALAR", 1, None, true);
        let mut tracks = vec![(vec![], vec![], vec![]); nb];
        for f in 0..frames {
            let p = crate::render::frame_ctx(doc, f as f32).pose;
            for i in 0..nb {
                let (t, q, s) = trs(&p.locals[i], is_root(i));
                tracks[i].0.extend_from_slice(&t);
                tracks[i].1.extend_from_slice(&q);
                tracks[i].2.extend_from_slice(&s);
            }
            progress(0.4 + 0.5 * (f + 1) as f32 / frames as f32);
        }
        let (mut samplers, mut channels) = (vec![], vec![]);
        for (i, (t, q, s)) in tracks.iter().enumerate() {
            for (data, kind, per, path) in [(t, "VEC3", 3, "translation"), (q, "VEC4", 4, "rotation"), (s, "VEC3", 3, "scale")] {
                // قناة ثابتة مثل الراحة ما تنكتب
                if data.chunks(per).all(|c| c.iter().zip(&data[..per]).all(|(a, b)| (a - b).abs() < 1e-6)) && {
                    let (rt, rq, rs) = trs(&crate::anim::Local::rest(&doc.bones[i]), is_root(i));
                    let r: &[f32] = if path == "translation" { &rt } else if path == "rotation" { &rq } else { &rs };
                    r.iter().zip(&data[..per]).all(|(a, b)| (a - b).abs() < 1e-6)
                } { continue; }
                let out = bin.floats(data, kind, per, None, false);
                samplers.push(json!({"input": a_time, "output": out, "interpolation": "LINEAR"}));
                channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": i + 2, "path": path}}));
            }
        }
        if !channels.is_empty() { animations.push(json!({"name": doc.name, "samplers": samplers, "channels": channels})); }
    }

    while bin.data.len() % 4 != 0 { bin.data.push(0); }
    let joint_nodes: Vec<usize> = (1..nb + 2).collect();
    let mut gltf = json!({
        "asset": {"version": "2.0", "generator": "Risha"},
        "scene": 0, "scenes": [{"nodes": [0, 1]}], "nodes": nodes,
        "meshes": [{"primitives": [{"attributes": {"POSITION": a_pos, "COLOR_0": a_col, "JOINTS_0": a_joint, "WEIGHTS_0": a_weight}, "indices": a_index, "material": 0}]}],
        "materials": [{"name": "ألوان", "doubleSided": true, "alphaMode": "BLEND", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 1.0}, "extensions": {"KHR_materials_unlit": {}}}],
        "extensionsUsed": ["KHR_materials_unlit"],
        "skins": [{"joints": joint_nodes, "inverseBindMatrices": a_ibm, "skeleton": 1}],
        "buffers": [{"byteLength": bin.data.len()}], "bufferViews": bin.views, "accessors": bin.accessors,
    });
    if !animations.is_empty() { gltf["animations"] = json!(animations); }
    let mut text = serde_json::to_vec(&gltf).map_err(|e| e.to_string())?;
    while text.len() % 4 != 0 { text.push(b' '); }
    let mut out = b"glTF".to_vec();
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&((12 + 8 + text.len() + 8 + bin.data.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin.data);
    progress(1.0);
    let mut notes = vec!["انتقل رسم الإطار الأول وحركة العظام. تبديل الرسومات والمؤثرات والكاميرا ما تنتقل.".to_string()];
    if images { notes.push("طبقات الصور ما انتقلت.".into()); }
    Ok(Exported { bytes: out, ext: "glb", notes, frames })
}
