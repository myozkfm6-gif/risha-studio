//! الرجعة لموهو: ملف موهو الأصلي ينحفظ جوّا مشروع ريشة، والتصدير يرجعه نفسه (رسومات، عظام، عظام ذكية، تبديل)
//! بعد ما نبدل بيه حركة العظام الي تغيرت بريشة بس. العظام الي ما انلمست تبقى بمفاتيحها الأصلية حرفياً.
use super::moho::sample;
use super::{sparse_keys, Imported};
use crate::exchange::Exported;
use crate::geom::{wrap_angle, Affine};
use crate::model::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};

pub const META: &str = "moho_rig";
pub const MIME: &str = "application/x-moho-source";
const PROJECT: &str = "Project.mohoproj";
/// أكبر من هذا ما ينحفظ الأصل (حتى مشروع ريشة ما يثقل على الموبايل).
const LIMIT: usize = 96 << 20;

/// يحفظ مشروع موهو الأصلي (ويا وسائطه من نفس الملف) كأصل داخل مشروع ريشة.
pub fn keep_source(im: &mut Imported, project: &[u8], files: &HashMap<String, Vec<u8>>) {
    if im.doc.bones.is_empty() || project.len() > LIMIT { im.doc.meta.remove(META); return; }
    let pack = || -> Result<Vec<u8>, String> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let e = |e: zip::result::ZipError| e.to_string();
        z.start_file(PROJECT, o).map_err(e)?;
        z.write_all(project).map_err(|e| e.to_string())?;
        let other = |n: &str| { let l = n.to_lowercase(); !(l.ends_with(".mohoproj") || l.ends_with(".animeproj") || l.ends_with(".moho") || l.ends_with(".anime")) };
        let mut names: Vec<&String> = files.keys().filter(|n| other(n)).collect();
        names.sort();
        if names.iter().map(|n| files[*n].len()).sum::<usize>() < LIMIT / 3 {
            for n in names { z.start_file(n.as_str(), o).map_err(e)?; z.write_all(&files[n]).map_err(|e| e.to_string())?; }
        }
        Ok(z.finish().map_err(e)?.into_inner())
    };
    let Ok(bytes) = pack() else { im.doc.meta.remove(META); return };
    let id = im.doc.alloc();
    im.doc.assets.push(AssetRef { id, name: "moho".into(), mime: MIME.into(), width: 0, height: 0 });
    im.assets.insert(id, bytes);
}

/// مشروع بدون أصل حديث يرجعله (ملف نصي قديم).
pub fn drop_source(im: &mut Imported) { im.doc.meta.remove(META); }

/// هل المشروع بيه أصل موهو نكدر نرجعله؟
pub fn available(doc: &Document) -> bool { doc.meta.contains_key(META) && doc.assets.iter().any(|a| a.mime == MIME) }

fn find<'a>(ls: &'a mut Vec<Value>, uuid: &str, name: &str, n: usize) -> Option<&'a mut Value> {
    let hit = |l: &Value| l.pointer("/skeleton/bones").and_then(|b| b.as_array()).map_or(false, |b| b.len() == n)
        && if uuid.is_empty() { l.get("name").and_then(|x| x.as_str()) == Some(name) } else { l.get("uuid").and_then(|x| x.as_str()) == Some(uuid) };
    for l in ls.iter_mut() {
        if hit(l) { return Some(l); }
        if let Some(k) = l.get_mut("layers").and_then(|k| k.as_array_mut()) { if let Some(x) = find(k, uuid, name, n) { return Some(x); } }
    }
    None
}

/// يبدل مفاتيح قناة موهو ويخلي باقيها (حركات العظام الذكية جوّا actions) مثل ما هي.
fn put(b: &mut Value, key: &str, kind: &str, frames: &[i64], vals: Vec<Value>, step: bool) {
    let old = b.get(key).cloned().unwrap_or(Value::Null);
    let first = old.get("val").and_then(|v| v.as_array()).and_then(|a| a.first()).cloned().or(if old.is_object() || old.is_null() { None } else { Some(old.clone()) }).unwrap_or_else(|| vals[0].clone());
    let mut key0 = old.pointer("/interp/0").filter(|o| o.is_object()).cloned().unwrap_or(json!({"in":1,"h":0,"s":false,"t":0}));
    key0["im"] = json!(if step { 3 } else { 0 }); key0["v1"] = json!(0.1); key0["v2"] = json!(0.5);
    let mut o = if old.get("when").is_some() { old } else { json!({"type": kind}) };
    let mut when = vec![json!(0)]; let mut val = vec![first];
    for (f, v) in frames.iter().zip(vals) { when.push(json!(f)); val.push(v); }
    o["interp"] = Value::Array(vec![key0; when.len()]);
    o["when"] = Value::Array(when); o["val"] = Value::Array(val);
    b[key] = o;
}

pub fn export(doc: &Document, assets: &HashMap<Id, Vec<u8>>) -> Result<Exported, String> {
    let miss = "هذا المشروع مو جاي من ملف موهو (أو انستورد بنسخة قديمة من ريشة): استعمل تصدير موهو العادي، أو افتح ملف موهو من جديد";
    let map: Value = doc.meta.get(META).and_then(|m| serde_json::from_str(m).ok()).ok_or(miss)?;
    let src = doc.assets.iter().find(|a| a.mime == MIME).and_then(|a| assets.get(&a.id)).ok_or(miss)?;
    let mut z = zip::ZipArchive::new(Cursor::new(src.as_slice())).map_err(|e| e.to_string())?;
    let mut project = vec![]; let mut rest: Vec<(String, Vec<u8>)> = vec![];
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let mut v = vec![]; f.read_to_end(&mut v).map_err(|e| e.to_string())?;
        if f.name() == PROJECT { project = v } else { rest.push((f.name().to_string(), v)); }
    }
    let mut p: Value = serde_json::from_slice(&project).map_err(|e| e.to_string())?;
    drop(project);
    let num = |k: &str| map.get(k).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let (start, k, cx, cy) = (num("start") as i64, num("k"), num("cx"), num("cy"));
    let n = doc.frames.max(1);
    // المقارنة ويا نفس الملف لمّا ينستورد من جديد (مو ويا القناة الخام): قيود موهو وتنفسه وتحجيمه الي حسبناها بالاستيراد ما تنحسب «تغيير».
    // العظام الذكية تنطفي بالطرفين: موهو يطبق حركتها بنفسه من تدوير عظمة التحكم، فما ننخبزها مرتين.
    let files: HashMap<String, Vec<u8>> = rest.iter().cloned().collect();
    let base = super::moho::import_with("", &p, &files)?.doc;
    drop(files);
    let base_map: Value = base.meta.get(META).and_then(|m| serde_json::from_str(m).ok()).ok_or(miss)?;
    let locals = |d: &Document| -> Vec<Vec<crate::anim::Local>> {
        let mut d = d.clone(); d.smart_bones.clear(); d.layers.clear();
        (0..n).map(|f| crate::anim::evaluate_keys(&d, f as f32).locals).collect()
    };
    let (poses, was) = (locals(doc), locals(&base));
    let (mut changed, mut kept, mut lost, mut squash) = (0usize, 0usize, 0usize, false);
    let mut known = std::collections::HashSet::new();
    for (ri, rig) in map.get("rigs").and_then(|r| r.as_array()).into_iter().flatten().enumerate() {
        let bids: Vec<Id> = base_map.pointer(&format!("/rigs/{ri}/ids")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
        let ids: Vec<Id> = rig.get("ids").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_u64()).collect()).unwrap_or_default();
        known.extend(ids.iter().copied());
        let nums = |key: &str| -> Vec<f64> { rig.get(key).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default() };
        let m = nums("root"); if m.len() != 6 { continue; }
        let det = m[0] * m[3] - m[1] * m[2];
        if det.abs() < 1e-12 { lost += ids.len(); continue; }
        let (mir, rs) = (det < 0.0, det.abs().sqrt());
        let up = nums("up");
        let up = (up.len() == 6).then(|| Affine { a: up[0] as f32, b: up[1] as f32, c: up[2] as f32, d: up[3] as f32, tx: up[4] as f32, ty: up[5] as f32 });
        let st = |key: &str| rig.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Some(layer) = p.get_mut("layers").and_then(|l| l.as_array_mut()).and_then(|l| find(l, &st("uuid"), &st("name"), ids.len())) else { lost += ids.len(); continue };
        let bs = layer.pointer_mut("/skeleton/bones").and_then(|b| b.as_array_mut()).unwrap();
        if bids.len() != ids.len() { lost += ids.len(); continue; }
        for ((b, id), bid) in bs.iter_mut().zip(&ids).zip(&bids) {
            let (Some(bi), Some(oi)) = (doc.bone_index(*id), base.bone_index(*bid)) else { lost += 1; continue };
            let is_root = b.get("parent").and_then(|v| v.as_i64()).unwrap_or(-1) < 0;
            let raw = |b: &Value, key: &str, f: i64, i: usize, d: f64| b.get(key).map(|c| sample(c, f as f64)).and_then(|v| v.get(i).copied()).unwrap_or(d);
            // من إحداثيات ريشة لإحداثيات هيكل موهو
            let conv = |l: &crate::anim::Local| -> (f64, f64, f64) {
                let (mut x, mut y, mut rot) = (l.x, l.y, l.rot);
                if !is_root {
                    return (x as f64 / (k * rs), if mir { y as f64 } else { -y as f64 } / (k * rs), if mir { rot as f64 } else { -rot as f64 });
                }
                if let Some(w) = &up { (x, y) = w.apply(x, y); let a = w.angle(); rot = if w.det() < 0.0 { a - rot } else { a + rot }; }
                let (dx, dy) = ((x as f64 - cx) / k - m[4], (cy - y as f64) / k - m[5]);
                let (s, c) = (-rot as f64).sin_cos();
                ((m[3] * dx - m[2] * dy) / det, (m[0] * dy - m[1] * dx) / det, ((m[0] * s - m[1] * c) / det).atan2((m[3] * c - m[2] * s) / det))
            };
            let (mut xs, mut ys, mut rots, mut scs, mut fh, mut fv) = (vec![], vec![], vec![], vec![], vec![], vec![]);
            let mut diff = [false; 5];
            let mut turn = 0.0f64;
            for (f, (pose, was)) in poses.iter().zip(&was).enumerate() {
                let (l, o) = (&pose[bi], &was[oi]);
                let mf = start + f as i64;
                let ((nx, ny, na), (ox, oy, oa)) = (conv(l), conv(o));
                // فرق الزاوية متصل بين الإطارات حتى اللفة الكاملة تبقى لفة
                turn += wrap_angle((na - oa - turn) as f32) as f64;
                diff[0] |= (l.x - o.x).abs() > 0.02 || (l.y - o.y).abs() > 0.02;
                diff[1] |= turn.abs() > 0.0005;
                diff[2] |= (l.sx.abs() - o.sx.abs()).abs() > 0.0005;
                diff[3] |= (l.sx < 0.0) != (o.sx < 0.0);
                diff[4] |= (l.sy < 0.0) != (o.sy < 0.0);
                squash |= (l.sy.abs() - o.sy.abs()).abs() > 0.01;
                xs.push((raw(b, "anim_pos", mf, 0, 0.0) + nx - ox) as f32); ys.push((raw(b, "anim_pos", mf, 1, 0.0) + ny - oy) as f32);
                rots.push((raw(b, "anim_angle", mf, 0, 0.0) + turn) as f32);
                let ratio = if o.sx.abs() > 1e-4 { l.sx.abs() / o.sx.abs() } else { 1.0 };
                scs.push(raw(b, "anim_scale", mf, 0, 1.0) as f32 * ratio);
                let flip = |key: &str| super::moho::flip_at(b.get(key), mf as f64);
                fh.push(flip("flip_h") ^ ((l.sx < 0.0) != (o.sx < 0.0))); fv.push(flip("flip_v") ^ ((l.sy < 0.0) != (o.sy < 0.0)));
            }
            let at = |v: &std::collections::BTreeSet<u32>| -> Vec<i64> { v.iter().map(|f| start + *f as i64).collect() };
            let keys = |v: &[f32], tol: f32| -> std::collections::BTreeSet<u32> { sparse_keys(v, tol).iter().map(|k| k.frame as u32).chain([0]).collect() };
            let val = |v: f32| json!((v as f64 * 1e6).round() / 1e6);
            if diff[0] {
                let t = (0.05 / k / rs) as f32;
                let ks: std::collections::BTreeSet<u32> = keys(&xs, t).union(&keys(&ys, t)).copied().collect();
                put(b, "anim_pos", "Vec2", &at(&ks), ks.iter().map(|&f| json!({"x": val(xs[f as usize]), "y": val(ys[f as usize])})).collect(), false);
            }
            if diff[1] { let ks = keys(&rots, 0.0004); put(b, "anim_angle", "Val", &at(&ks), ks.iter().map(|&f| val(rots[f as usize])).collect(), false); }
            if diff[2] { let ks = keys(&scs, 0.0004); put(b, "anim_scale", "Val", &at(&ks), ks.iter().map(|&f| val(scs[f as usize])).collect(), false); }
            for (d, key, v) in [(diff[3], "flip_h", &fh), (diff[4], "flip_v", &fv)] {
                if !d { continue; }
                let ks: std::collections::BTreeSet<u32> = (0..v.len()).filter(|&i| i == 0 || v[i] != v[i - 1]).map(|i| i as u32).collect();
                put(b, key, "Bool", &at(&ks), ks.iter().map(|&f| json!(v[f as usize])).collect(), true);
            }
            if diff.iter().any(|d| *d) { changed += 1 } else { kept += 1 }
        }
    }
    if let Some(pd) = p.get_mut("project_data") {
        let s0 = pd.get("start_frame").and_then(|v| v.as_i64()).unwrap_or(1);
        // نهاية المشروع تتغير بس إذا المستخدم طوّل أو قصّر بريشة
        if doc.frames != base.frames { pd["end_frame"] = json!(s0 + n as i64 - 1); }
    }
    let mut w = zip::ZipWriter::new(Cursor::new(vec![]));
    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let e = |e: zip::result::ZipError| e.to_string();
    w.start_file(PROJECT, o).map_err(e)?;
    serde_json::to_writer(&mut w, &p).map_err(|e| e.to_string())?;
    for (name, data) in rest { w.start_file(name.as_str(), o).map_err(e)?; w.write_all(&data).map_err(|e| e.to_string())?; }
    let mut notes = vec![format!("ملف موهو الأصلي بعظامه ورسوماته: {changed} عظمة أخذت حركتها من ريشة، و{kept} بقت بمفاتيحها الأصلية.")];
    notes.push("الرسم الجديد أو تعديل الرسومات والألوان الي سويته بريشة ما ينتقل بهذا التصدير (للرسم استعمل موهو العادي).".into());
    let extra = doc.bones.iter().filter(|b| !known.contains(&b.id)).count();
    if extra > 0 { notes.push(format!("{extra} عظمة ضفتها بريشة ما موجودة بالملف الأصلي وما انتقلت.")); }
    if lost > 0 { notes.push(format!("{lost} عظمة من الأصل انحذفت بريشة أو ما لقيناها، بقت مثل الأصل.")); }
    if squash { notes.push("المط بالعرض (مثل كبسة القفز) ما موجود بعظام موهو وما انتقل.".into()); }
    Ok(Exported { bytes: w.finish().map_err(e)?.into_inner(), ext: "moho", notes, frames: n })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// ملف بعظام متداخلة داخل طبقة مقلوبة ومكبّرة، ومجموعة ثانية مربوطة بعظمة.
    fn project() -> Vec<u8> {
        let ch = |v: Value| json!({"type":"Val","when":[0],"val":[v],"interp":[{"im":1,"v1":0.1,"v2":0.5}]});
        let v2 = |x: f64, y: f64| json!({"type":"Vec2","when":[0],"val":[{"x":x,"y":y}],"interp":[{"im":1,"v1":0.1,"v2":0.5}]});
        let bone = |n: &str, p: i64, x: f64, y: f64, a: f64| json!({"name":n,"parent":p,"length":0.3,"anim_pos":v2(x, y),"anim_angle":ch(json!(a)),"anim_scale":ch(json!(1.0))});
        serde_json::to_vec(&json!({"extra":"يبقى","project_data":{"width":320,"height":200,"fps":24,"start_frame":1,"end_frame":12},
          "layers":[{"type":"BoneLayer","uuid":"A","name":"rig","visible":true,"parent_bone":-1,
            "transforms":{"scale":{"type":"Vec3","when":[0],"val":[{"x":-0.8,"y":0.8,"z":0.8}]},"translation":{"type":"Vec3","when":[0],"val":[{"x":0.2,"y":0.1,"z":0.0}]}},
            "skeleton":{"bones":[bone("body", -1, 0.1, -0.4, 1.5), bone("arm", 0, 0.3, 0.0, 0.7)]},
            "layers":[{"type":"BoneLayer","uuid":"B","name":"head","visible":true,"parent_bone":1,"skeleton":{"bones":[bone("head", -1, 0.4, 0.3, 0.2), bone("ear", 0, 0.3, 0.0, -0.6)]},"layers":[]}]}]})).unwrap()
    }
    fn load(bytes: &[u8]) -> crate::io::Loaded {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        let (bytes, is_zip) = (bytes, bytes.starts_with(b"PK"));
        let b = if is_zip { bytes.to_vec() } else {
            z.start_file(PROJECT, zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(bytes).unwrap(); z.finish().unwrap().into_inner()
        };
        let mut im = {
            let mut a = zip::ZipArchive::new(Cursor::new(b)).unwrap(); let mut v = vec![]; a.by_name(PROJECT).unwrap().read_to_end(&mut v).unwrap();
            let j: Value = serde_json::from_slice(&v).unwrap();
            let mut im = crate::import::moho::import("t", &j).unwrap(); keep_source(&mut im, &v, &HashMap::new()); im
        };
        // طبقة وهمية حتى الحفظ يقبل (الملف عظام بس)
        im.doc.layers.clear();
        crate::io::Loaded { doc: im.doc, assets: im.assets, warnings: vec![] }
    }
    fn read(b: &[u8]) -> Value { let mut a = zip::ZipArchive::new(Cursor::new(b)).unwrap(); let mut v = vec![]; a.by_name(PROJECT).unwrap().read_to_end(&mut v).unwrap(); serde_json::from_slice(&v).unwrap() }

    #[test]
    fn untouched_project_goes_back_identical() {
        let l = load(&project());
        let ex = export(&l.doc, &l.assets).unwrap();
        assert_eq!(read(&ex.bytes), serde_json::from_slice::<Value>(&project()).unwrap());
    }

    #[test]
    fn risha_motion_comes_back_the_same_from_moho() {
        let mut l = load(&project());
        for (i, b) in l.doc.bones.clone().iter().enumerate() {
            let mut t = |channel: Channel, base: f32, d: [f32; 3]| {
                l.doc.tracks.retain(|t| !(t.target == Target::Bone(b.id) && t.channel == channel));
                let keys = [0.0, 5.0, 11.0].iter().zip(d).map(|(f, d)| Key { frame: *f, value: base + d, interp: Interp::Linear }).collect();
                l.doc.tracks.push(Track { target: Target::Bone(b.id), channel, keys });
            };
            t(Channel::Rot, b.rot, [0.1, 0.9 - i as f32 * 0.5, -0.7]);
            if i % 2 == 0 { t(Channel::X, b.x, [0.0, 14.0, -6.0]); t(Channel::Y, b.y, [3.0, -9.0, 0.0]); t(Channel::Sx, b.sx, [0.0, 0.3, 0.1]); }
        }
        let ex = export(&l.doc, &l.assets).unwrap();
        assert!(ex.notes[0].contains("4 عظمة أخذت"), "{:?}", ex.notes);
        assert_eq!(read(&ex.bytes)["extra"], "يبقى");
        let r = load(&ex.bytes);
        for f in 0..12 {
            let w = |d: &Document| crate::rig::world(d, &crate::anim::evaluate_keys(d, f as f32).locals);
            for (a, b) in w(&l.doc).iter().zip(w(&r.doc)) {
                assert!((a.tx - b.tx).abs() < 0.3 && (a.ty - b.ty).abs() < 0.3, "إطار {f}: {a:?} {b:?}");
                assert!((a.a - b.a).abs() < 0.01 && (a.b - b.b).abs() < 0.01, "إطار {f}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn project_without_source_says_so() {
        let mut l = load(&project()); l.doc.assets.clear();
        assert!(export(&l.doc, &l.assets).err().unwrap().contains("مو جاي من ملف موهو"));
    }
}
