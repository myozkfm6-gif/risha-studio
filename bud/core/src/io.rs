//! استيراد وتصدير: OBJ و STL و glTF الثنائي (glb).
use crate::math::*;
use crate::mesh::Mesh;

fn welded(pos: Vec<V3>, tris: Vec<[u32; 3]>) -> Result<Mesh, String> {
    if tris.is_empty() {
        return Err("الملف ما بيه أوجه".into());
    }
    if pos.iter().any(|p| p.iter().any(|c| !c.is_finite())) {
        return Err("الملف بيه أرقام غير صالحة".into());
    }
    let n = pos.len() as u32;
    if tris.iter().any(|t| t.iter().any(|&v| v >= n)) {
        return Err("وجه يشير لرأس غير موجود".into());
    }
    let mut m = Mesh::new(pos, tris);
    let (lo, hi) = m.bounds();
    m.merge_by_distance(dist(lo, hi) * 1e-6);
    Ok(m)
}

pub fn to_obj(meshes: &[(&str, &Mesh)]) -> String {
    use std::fmt::Write;
    let mut s = String::from("# Risha Bud\n");
    let mut base = 1;
    for (name, m) in meshes {
        let _ = writeln!(s, "o {}", name.replace(char::is_whitespace, "_"));
        for p in &m.pos {
            let _ = writeln!(s, "v {} {} {}", p[0], p[1], p[2]);
        }
        for n in &m.nor {
            let _ = writeln!(s, "vn {:.5} {:.5} {:.5}", n[0], n[1], n[2]);
        }
        // الأوجه الرباعية تنكتب رباعية
        let mut pending: std::collections::HashMap<(u32, u32), [u32; 3]> = Default::default();
        for t in &m.tris {
            let diag = (0..3).map(|i| {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                (i, (a.min(b), a.max(b)))
            }).find(|(_, e)| m.hidden.contains(e));
            let poly: Vec<u32> = match diag {
                None => t.to_vec(),
                Some((i, e)) => match pending.remove(&e) {
                    None => {
                        pending.insert(e, [t[i], t[(i + 1) % 3], t[(i + 2) % 3]]);
                        continue;
                    }
                    Some(o) => vec![o[0], t[(i + 2) % 3], o[1], o[2]],
                },
            };
            s.push('f');
            for v in poly {
                let k = v as usize + base;
                let _ = write!(s, " {k}//{k}");
            }
            s.push('\n');
        }
        for t in pending.values() {
            let [a, b, c] = t.map(|v| v as usize + base);
            let _ = writeln!(s, "f {a}//{a} {b}//{b} {c}//{c}");
        }
        base += m.pos.len();
    }
    s
}

pub fn from_obj(text: &str) -> Result<Mesh, String> {
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        match w.next() {
            Some("v") => {
                let v: Vec<f32> = w.take(3).filter_map(|x| x.parse().ok()).collect();
                if v.len() < 3 {
                    return Err("سطر رأس ناقص".into());
                }
                pos.push([v[0], v[1], v[2]]);
            }
            Some("f") => {
                let n = pos.len() as i64;
                let ids: Vec<u32> = w.filter_map(|x| x.split('/').next()?.parse::<i64>().ok())
                    .map(|i| if i < 0 { n + i } else { i - 1 })
                    .map(|i| u32::try_from(i).unwrap_or(u32::MAX)).collect();
                for k in 2..ids.len() {
                    tris.push([ids[0], ids[k - 1], ids[k]]);
                }
            }
            _ => {}
        }
    }
    welded(pos, tris)
}

pub fn to_stl(meshes: &[&Mesh]) -> Vec<u8> {
    let count: usize = meshes.iter().map(|m| m.tris.len()).sum();
    let mut out = vec![0u8; 80];
    out.extend((count as u32).to_le_bytes());
    for m in meshes {
        for (f, t) in m.tris.iter().enumerate() {
            let n = norm(m.face_cross(f));
            for p in std::iter::once(n).chain(t.map(|v| m.pos[v as usize])) {
                for c in p {
                    out.extend(c.to_le_bytes());
                }
            }
            out.extend([0, 0]);
        }
    }
    out
}

pub fn from_stl(data: &[u8]) -> Result<Mesh, String> {
    let mut pos = Vec::new();
    let binary = data.len() >= 84 && {
        let n = u32::from_le_bytes(data[80..84].try_into().unwrap()) as u64;
        84 + n * 50 == data.len() as u64
    };
    if binary {
        for rec in data[84..].chunks_exact(50) {
            for k in 0..3 {
                pos.push([0, 1, 2].map(|i| {
                    let at = 12 + k * 12 + i * 4;
                    f32::from_le_bytes(rec[at..at + 4].try_into().unwrap())
                }));
            }
        }
    } else {
        for line in std::str::from_utf8(data).map_err(|_| "ملف STL تالف")?.lines() {
            let mut w = line.split_whitespace();
            if w.next() == Some("vertex") {
                let v: Vec<f32> = w.filter_map(|x| x.parse().ok()).collect();
                if v.len() < 3 {
                    return Err("سطر رأس ناقص".into());
                }
                pos.push([v[0], v[1], v[2]]);
            }
        }
    }
    let tris = (0..pos.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
    pos.truncate(pos.len() / 3 * 3);
    welded(pos, tris)
}

pub fn to_glb(meshes: &[(&str, &Mesh)]) -> Vec<u8> {
    to_glb_anim(meshes, &[], &[])
}

/// حركة مخبوزة: لكل مجسم مواقع رؤوسه بكل عينة (فارغة = ثابت)، وtimes بالثواني
pub fn to_glb_anim(meshes: &[(&str, &Mesh)], frames: &[Vec<Vec<V3>>], times: &[f32]) -> Vec<u8> {
    use serde_json::json;
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut gm, mut nodes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut samplers, mut channels) = (Vec::new(), Vec::new());
    let mut time_accessor = None;
    for (i, (name, m)) in meshes.iter().enumerate() {
        let mut view = |bin: &mut Vec<u8>, bytes: Vec<u8>, target: u32| {
            views.push(json!({"buffer":0,"byteOffset":bin.len(),"byteLength":bytes.len(),"target":target}));
            bin.extend(bytes);
            views.len() - 1
        };
        let floats = |v: &[V3]| v.iter().flatten().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        let pv = view(&mut bin, floats(&m.pos), 34962);
        let nv = view(&mut bin, floats(&m.nor), 34962);
        let iv = view(&mut bin, m.tris.iter().flatten().flat_map(|c| c.to_le_bytes()).collect(), 34963);
        let (lo, hi) = m.bounds();
        let a = accessors.len();
        accessors.push(json!({"bufferView":pv,"componentType":5126,"count":m.pos.len(),"type":"VEC3","min":lo,"max":hi}));
        accessors.push(json!({"bufferView":nv,"componentType":5126,"count":m.nor.len(),"type":"VEC3"}));
        accessors.push(json!({"bufferView":iv,"componentType":5125,"count":m.tris.len()*3,"type":"SCALAR"}));
        nodes.push(json!({"mesh":gm.len(),"name":name}));
        let mut primitive = json!({"attributes":{"POSITION":a,"NORMAL":a+1},"indices":a+2});
        let moving = frames.get(i).filter(|f| f.len() == times.len() && f.len() > 1 && f.iter().all(|p| p.len() == m.pos.len()) && f.iter().any(|p| p != &m.pos));
        let mut mesh = json!({"name":name});
        if let Some(moving) = moving {
            let mut add_view = |bin: &mut Vec<u8>, bytes: Vec<u8>| {
                views.push(json!({"buffer":0,"byteOffset":bin.len(),"byteLength":bytes.len()}));
                bin.extend(bytes);
                views.len() - 1
            };
            let mut targets = Vec::new();
            for frame in moving {
                let delta: Vec<V3> = frame.iter().zip(&m.pos).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]).collect();
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for d in &delta {
                    for k in 0..3 {
                        (lo[k], hi[k]) = (lo[k].min(d[k]), hi[k].max(d[k]));
                    }
                }
                let v = add_view(&mut bin, floats(&delta));
                targets.push(json!({"POSITION":accessors.len()}));
                accessors.push(json!({"bufferView":v,"componentType":5126,"count":delta.len(),"type":"VEC3","min":lo,"max":hi}));
            }
            let n = moving.len();
            let input = *time_accessor.get_or_insert_with(|| {
                let v = add_view(&mut bin, times.iter().flat_map(|t| t.to_le_bytes()).collect());
                accessors.push(json!({"bufferView":v,"componentType":5126,"count":times.len(),"type":"SCALAR","min":[times[0]],"max":[times[times.len()-1]]}));
                accessors.len() - 1
            });
            let weights: Vec<u8> = (0..n * n).flat_map(|k| if k / n == k % n { 1.0f32 } else { 0.0 }.to_le_bytes()).collect();
            let v = add_view(&mut bin, weights);
            accessors.push(json!({"bufferView":v,"componentType":5126,"count":n*n,"type":"SCALAR"}));
            channels.push(json!({"sampler":samplers.len(),"target":{"node":i,"path":"weights"}}));
            samplers.push(json!({"input":input,"output":accessors.len()-1,"interpolation":"LINEAR"}));
            primitive["targets"] = json!(targets);
            mesh["weights"] = json!(vec![0.0; n]);
        }
        mesh["primitives"] = json!([primitive]);
        gm.push(mesh);
    }
    let mut doc = json!({"asset":{"version":"2.0","generator":"Risha Bud"},"scene":0,
        "scenes":[{"nodes":(0..nodes.len()).collect::<Vec<_>>()}],"nodes":nodes,"meshes":gm,
        "buffers":[{"byteLength":bin.len()}],"bufferViews":views,"accessors":accessors});
    if !channels.is_empty() {
        doc["animations"] = json!([{"name":"حركة","samplers":samplers,"channels":channels}]);
    }
    let mut js = serde_json::to_vec(&doc).unwrap();
    js.resize(js.len().div_ceil(4) * 4, b' ');
    bin.resize(bin.len().div_ceil(4) * 4, 0);
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + js.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((js.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(js);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

/// يقرا glb: كل المثلثات من كل الشبكات (مع تحويل العقد: إزاحة وتدوير وتكبير)
pub fn from_glb(data: &[u8]) -> Result<Mesh, String> {
    use serde_json::Value;
    let bad = || "ملف glb تالف أو نوعه غير مدعوم".to_string();
    let u32at = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    if data.get(..4) != Some(b"glTF") {
        return Err(bad());
    }
    let jl = u32at(12).ok_or_else(bad)?;
    let doc: Value = serde_json::from_slice(data.get(20..20 + jl).ok_or_else(bad)?).map_err(|_| bad())?;
    let bin = data.get(28 + jl..).ok_or_else(bad)?;
    let read = |acc: usize| -> Option<(Vec<f64>, usize)> {
        let a = &doc["accessors"][acc];
        let v = &doc["bufferViews"][a["bufferView"].as_u64()? as usize];
        let kind = a["componentType"].as_u64()?;
        let size = match kind { 5121 => 1, 5123 => 2, 5125 | 5126 => 4, _ => return None };
        let comps = match a["type"].as_str()? { "SCALAR" => 1, "VEC3" => 3, _ => return None };
        let count = a["count"].as_u64()? as usize;
        let start = (v["byteOffset"].as_u64().unwrap_or(0) + a["byteOffset"].as_u64().unwrap_or(0)) as usize;
        let stride = v["byteStride"].as_u64().map_or(size * comps, |s| s as usize);
        if count > bin.len() {
            return None;
        }
        let mut out = Vec::with_capacity(count * comps);
        for i in 0..count {
            for c in 0..comps {
                let at = start + i * stride + c * size;
                let b = bin.get(at..at + size)?;
                out.push(match kind {
                    5121 => b[0] as f64,
                    5123 => u16::from_le_bytes(b.try_into().ok()?) as f64,
                    5125 => u32::from_le_bytes(b.try_into().ok()?) as f64,
                    _ => f32::from_le_bytes(b.try_into().ok()?) as f64,
                });
            }
        }
        Some((out, comps))
    };
    let mut pos: Vec<V3> = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::new();
    let nodes = doc["nodes"].as_array().cloned().unwrap_or_default();
    let parent = |i: usize| nodes.iter().position(|n| n["children"].as_array().is_some_and(|c| c.iter().any(|x| x.as_u64() == Some(i as u64))));
    let vec3 = |v: &Value, d: f32| [0, 1, 2].map(|i| v[i].as_f64().map_or(d, |x| x as f32));
    for (ni, node) in nodes.iter().enumerate() {
        let Some(mi) = node["mesh"].as_u64() else { continue };
        for prim in doc["meshes"][mi as usize]["primitives"].as_array().ok_or_else(bad)? {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let (p, _) = read(prim["attributes"]["POSITION"].as_u64().ok_or_else(bad)? as usize).ok_or_else(bad)?;
            let base = pos.len() as u32;
            for c in p.chunks_exact(3) {
                let mut q = [c[0] as f32, c[1] as f32, c[2] as f32];
                let mut at = Some(ni);
                let mut depth = 0;
                while let (Some(i), true) = (at, depth < 32) {
                    let n = &nodes[i];
                    let s = vec3(&n["scale"], 1.0);
                    q = [q[0] * s[0], q[1] * s[1], q[2] * s[2]];
                    if n["rotation"].is_array() {
                        let r = &n["rotation"];
                        let g = |k: usize| r[k].as_f64().unwrap_or(0.0) as f32;
                        let (u, w) = ([g(0), g(1), g(2)], g(3));
                        let t = mul(cross(u, q), 2.0);
                        q = add(add(q, mul(t, w)), cross(u, t));
                    }
                    q = add(q, vec3(&n["translation"], 0.0));
                    at = parent(i);
                    depth += 1;
                }
                pos.push(q);
            }
            let idx: Vec<u32> = match prim["indices"].as_u64() {
                Some(a) => read(a as usize).ok_or_else(bad)?.0.iter().map(|&x| x as u32 + base).collect(),
                None => (base..pos.len() as u32).collect(),
            };
            tris.extend(idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]));
        }
    }
    welded(pos, tris)
}
