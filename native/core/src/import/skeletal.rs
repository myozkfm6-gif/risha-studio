//! مستورد ملفات الهياكل: Spine (JSON + atlas أو صور) و DragonBones (‎_ske.json‎ + ‎_tex.json/png‎).
//! نقرا الملف كبيانات ونبنيه بمحرك ريشة: كل عظمة عظمة، كل قطعة صورة طبقة مربوطة بعظمتها،
//! وكل حركة مفاتيح حقيقية على الخط الزمني (الحركات ورا بعض، واسم كل وحدة بـ meta "anim.<اسم>").
//! ما ندعيه وما نسويه: الشبكات المشوهة (mesh) والقيود (IK/path) تنذكر بالملاحظات ولا تنحسب.

use super::{key, Imported};
use crate::geom::Affine;
use crate::model::*;
use crate::raster::{decode_png, encode_png, Rgba};
use serde_json::Value;
use std::collections::HashMap;

/// عظمة بالصيغة الوسيطة (محورها y لتحت والدوران بالدرجات باتجاه عقارب الساعة).
struct SBone { name: String, parent: Option<usize>, x: f32, y: f32, rot: f32, sx: f32, sy: f32, len: f32 }
/// قطعة صورة على عظمة.
struct SPart { slot: String, attach: String, bone: usize, image: String, x: f32, y: f32, rot: f32, w: f32, h: f32, sx: f32, sy: f32, visible: bool, alpha: f32,
    /// شبكة: (u, v, x, y) بإحداثيات العظمة — نطابق الصورة عليها بأقرب تحويل.
    mesh: Option<Vec<(f32, f32, f32, f32)>> }
#[derive(Default)]
struct BoneTl { rot: Vec<(f32, f32, bool)>, tr: Vec<(f32, f32, f32, bool)>, sc: Vec<(f32, f32, f32, bool)> }
struct SAnim { name: String, dur: f32, bones: HashMap<usize, BoneTl>, slots: HashMap<String, Vec<(f32, Option<String>)>> }

/// قيد IK: العظام (١ أو ٢)، الهدف، اتجاه الثني، الخلط، الترتيب.
struct SIk { bones: Vec<usize>, target: usize, bend: f32, mix: f32, order: i64 }
struct Skel { name: String, fps: f32, bones: Vec<SBone>, parts: Vec<SPart>, anims: Vec<SAnim>, notes: Vec<String>, iks: Vec<SIk> }

fn f(v: &Value, k: &str, d: f32) -> f32 { v.get(k).and_then(|x| x.as_f64()).map(|x| x as f32).unwrap_or(d) }
fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> { v.get(k).and_then(|x| x.as_str()) }

pub fn is_spine(v: &Value) -> bool { v.get("bones").map_or(false, |b| b.is_array()) && (v.get("skeleton").is_some() || v.get("slots").is_some()) }
pub fn is_dragonbones(v: &Value) -> bool { v.get("armature").map_or(false, |a| a.is_array()) }

// ───────── Spine ─────────

fn spine(v: &Value, title: &str) -> Result<Skel, String> {
    let mut notes = vec![];
    let ver = v["skeleton"]["spine"].as_str().unwrap_or("").to_string();
    let mut bones: Vec<SBone> = vec![];
    let mut idx: HashMap<String, usize> = HashMap::new();
    for b in v["bones"].as_array().ok_or("Spine بدون عظام")? {
        let name = s(b, "name").ok_or("عظمة بدون اسم")?.to_string();
        let parent = s(b, "parent").and_then(|p| idx.get(p).copied());
        if b.get("transform").and_then(|t| t.as_str()).map_or(false, |t| t != "normal") || b.get("inherit").and_then(|t| t.as_str()).map_or(false, |t| t != "normal") {
            notes.push(format!("العظمة «{name}» بيها وراثة تحويل خاصة؛ انحسبت وراثة عادية"));
        }
        // Spine: y لفوق والدوران عكس عقارب الساعة → نقلب y والدوران.
        idx.insert(name.clone(), bones.len());
        bones.push(SBone { name, parent, x: f(b, "x", 0.0), y: -f(b, "y", 0.0), rot: -f(b, "rotation", 0.0), sx: f(b, "scaleX", 1.0), sy: f(b, "scaleY", 1.0), len: f(b, "length", 0.0) });
    }
    // الجلد الافتراضي: صيغة 3.8+ مصفوفة، والأقدم كائن.
    let skins = &v["skins"];
    let def: Option<&Value> = if let Some(a) = skins.as_array() {
        a.iter().find(|x| s(x, "name") == Some("default")).or(a.first()).map(|x| &x["attachments"])
    } else {
        skins.get("default")
    };
    if skins.as_array().map_or(false, |a| a.len() > 1) || skins.as_object().map_or(false, |o| o.len() > 1) {
        notes.push("الملف بيه أكثر من جلد؛ استوردنا الجلد الافتراضي".into());
    }
    let mut world: Vec<Affine> = vec![];
    for b in &bones {
        let l = Affine::trs(b.x, b.y, b.rot.to_radians(), b.sx, b.sy);
        world.push(b.parent.map(|p| world[p].mul(&l)).unwrap_or(l));
    }
    let mut parts = vec![];
    let mut mesh = 0;
    let mut meshes = 0;
    for sl in v["slots"].as_array().cloned().unwrap_or_default() {
        let sname = s(&sl, "name").unwrap_or("").to_string();
        let Some(&bi) = s(&sl, "bone").and_then(|b| idx.get(b)) else { continue };
        let cur = s(&sl, "attachment").map(|x| x.to_string());
        let alpha = s(&sl, "color").filter(|c| c.len() == 8).and_then(|c| u8::from_str_radix(&c[6..8], 16).ok()).map(|a| a as f32 / 255.0).unwrap_or(1.0);
        let Some(atts) = def.and_then(|d| d.get(&sname)).and_then(|a| a.as_object()) else { continue };
        for (aname, a) in atts {
            let ty = s(a, "type").unwrap_or("region");
            if ty == "mesh" || ty == "linkedmesh" {
                // linkedmesh ياخذ رؤوس الشبكة الأم وصورته هو.
                let src = if ty == "linkedmesh" { s(a, "parent").and_then(|pn| atts.get(pn)).unwrap_or(a) } else { a };
                let uvs: Vec<f32> = src["uvs"].as_array().map(|x| x.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect()).unwrap_or_default();
                let vs: Vec<f32> = src["vertices"].as_array().map(|x| x.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect()).unwrap_or_default();
                let n = uvs.len() / 2;
                if n < 3 { mesh += 1; continue; }
                let (owner, pts): (usize, Vec<(f32, f32, f32, f32)>) = if vs.len() == uvs.len() {
                    (bi, (0..n).map(|i| (uvs[2 * i], uvs[2 * i + 1], vs[2 * i], -vs[2 * i + 1])).collect())
                } else {
                    // رؤوس موزونة: نحسب موقعها بالعالم ونختار العظمة الأثقل.
                    let mut wsum: HashMap<usize, f32> = HashMap::new();
                    let mut wp = vec![];
                    let mut k = 0;
                    for _ in 0..n {
                        let Some(&c) = vs.get(k) else { break };
                        k += 1;
                        let (mut x, mut y) = (0.0, 0.0);
                        for _ in 0..c as usize {
                            if k + 3 >= vs.len() + 1 { break; }
                            let (b, bx, by, w) = (vs[k] as usize, vs[k + 1], -vs[k + 2], vs[k + 3]);
                            k += 4;
                            if let Some(m) = world.get(b) { let (px, py) = m.apply(bx, by); x += px * w; y += py * w; *wsum.entry(b).or_default() += w; }
                        }
                        wp.push((x, y));
                    }
                    if wp.len() != n { mesh += 1; continue; }
                    let owner = wsum.into_iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|x| x.0).unwrap_or(bi);
                    let inv = world[owner].invert().unwrap_or_default();
                    (owner, (0..n).map(|i| { let (lx, ly) = inv.apply(wp[i].0, wp[i].1); (uvs[2 * i], uvs[2 * i + 1], lx, ly) }).collect())
                };
                meshes += 1;
                let image = s(a, "path").or(s(a, "name")).unwrap_or(aname).to_string();
                parts.push(SPart { slot: sname.clone(), attach: aname.clone(), bone: owner, image, x: 0.0, y: 0.0, rot: 0.0, w: 0.0, h: 0.0, sx: 1.0, sy: 1.0,
                    visible: cur.as_deref() == Some(aname.as_str()), alpha, mesh: Some(pts) });
                continue;
            }
            if ty != "region" { continue; }
            let image = s(a, "path").or(s(a, "name")).unwrap_or(aname).to_string();
            parts.push(SPart { slot: sname.clone(), attach: aname.clone(), bone: bi, image, x: f(a, "x", 0.0), y: -f(a, "y", 0.0), rot: -f(a, "rotation", 0.0),
                w: f(a, "width", 0.0), h: f(a, "height", 0.0), sx: f(a, "scaleX", 1.0), sy: f(a, "scaleY", 1.0), visible: cur.as_deref() == Some(aname.as_str()), alpha, mesh: None });
        }
    }
    if meshes > 0 { notes.push(format!("{meshes} قطعة شبكة (mesh) انستوردت كصورة مربوطة بأثقل عظمة؛ التشويه المرن داخل القطعة ما ينحسب")); }
    if mesh > 0 { notes.push(format!("{mesh} قطعة شبكة تالفة ما انستوردت")); }
    let mut iks = vec![];
    for (i, k) in v["ik"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let bs: Vec<usize> = k["bones"].as_array().map(|a| a.iter().filter_map(|b| b.as_str().and_then(|n| idx.get(n).copied())).collect()).unwrap_or_default();
        let Some(&t) = s(k, "target").and_then(|n| idx.get(n)) else { continue };
        if bs.is_empty() || bs.len() > 2 { continue; }
        // y انقلب، فاتجاه الثني ينعكس.
        let bend = if k.get("bendPositive").and_then(|b| b.as_bool()).unwrap_or(true) { -1.0 } else { 1.0 };
        iks.push(SIk { bones: bs, target: t, bend, mix: f(k, "mix", 1.0), order: k.get("order").and_then(|o| o.as_i64()).unwrap_or(0) * 1000 + i as i64 });
    }
    let mut anims = vec![];
    if let Some(m) = v["animations"].as_object() {
        for (an, a) in m {
            let mut sa = SAnim { name: an.clone(), dur: 0.0, bones: HashMap::new(), slots: HashMap::new() };
            let stepped = |k: &Value| k.get("curve").and_then(|c| c.as_str()) == Some("stepped");
            if let Some(bm) = a["bones"].as_object() {
                for (bn, tl) in bm {
                    let Some(&bi) = idx.get(bn) else { continue };
                    let e = sa.bones.entry(bi).or_default();
                    for k in tl["rotate"].as_array().cloned().unwrap_or_default() {
                        let ang = k.get("angle").or(k.get("value")).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32;
                        e.rot.push((f(&k, "time", 0.0), -ang, stepped(&k)));
                    }
                    for k in tl["translate"].as_array().cloned().unwrap_or_default() { e.tr.push((f(&k, "time", 0.0), f(&k, "x", 0.0), -f(&k, "y", 0.0), stepped(&k))); }
                    for k in tl["scale"].as_array().cloned().unwrap_or_default() { e.sc.push((f(&k, "time", 0.0), f(&k, "x", 1.0), f(&k, "y", 1.0), stepped(&k))); }
                }
            }
            if let Some(sm) = a["slots"].as_object() {
                for (sn, tl) in sm {
                    let ks: Vec<(f32, Option<String>)> = tl["attachment"].as_array().cloned().unwrap_or_default().iter().map(|k| (f(k, "time", 0.0), s(k, "name").map(|x| x.to_string()))).collect();
                    if !ks.is_empty() { sa.slots.insert(sn.clone(), ks); }
                }
            }
            let mut dur: f32 = 0.0;
            for t in sa.bones.values() {
                for k in &t.rot { dur = dur.max(k.0); }
                for k in &t.tr { dur = dur.max(k.0); }
                for k in &t.sc { dur = dur.max(k.0); }
            }
            for t in sa.slots.values() { for k in t { dur = dur.max(k.0); } }
            sa.dur = dur;
            anims.push(sa);
        }
    }
    if !ver.is_empty() { notes.push(format!("ملف Spine نسخة {ver}؛ المنحنيات البيزيه انحسبت خطية")); }
    Ok(Skel { name: title.into(), fps: f(&v["skeleton"], "fps", 30.0).clamp(12.0, 60.0), bones, parts, anims, notes, iks })
}

// ───────── DragonBones ─────────

fn dragonbones(v: &Value, title: &str) -> Result<Skel, String> {
    let arms = v["armature"].as_array().ok_or("DragonBones بدون هيكل")?;
    // الهيكل الرئيسي: الي بيه أكثر قطع وعظام.
    let arm = arms.iter().max_by_key(|a| a["slot"].as_array().map_or(0, |x| x.len()) * 1000 + a["bone"].as_array().map_or(0, |x| x.len())).ok_or("DragonBones بدون هيكل")?;
    let mut notes = vec![];
    if arms.len() > 1 { notes.push(format!("الملف بيه {} هياكل؛ استوردنا الرئيسي «{}»", arms.len(), s(arm, "name").unwrap_or(""))); }
    let fps = f(arm, "frameRate", f(v, "frameRate", 24.0)).clamp(12.0, 60.0);
    let mut bones = vec![];
    let mut idx: HashMap<String, usize> = HashMap::new();
    for b in arm["bone"].as_array().ok_or("DragonBones بدون عظام")? {
        let name = s(b, "name").unwrap_or("bone").to_string();
        let parent = s(b, "parent").and_then(|p| idx.get(p).copied());
        let t = &b["transform"];
        idx.insert(name.clone(), bones.len());
        bones.push(SBone { name, parent, x: f(t, "x", 0.0), y: f(t, "y", 0.0), rot: f(t, "skY", 0.0), sx: f(t, "scX", 1.0), sy: f(t, "scY", 1.0), len: f(b, "length", 0.0) });
    }
    let mut world: Vec<Affine> = vec![];
    for b in &bones {
        let l = Affine::trs(b.x, b.y, b.rot.to_radians(), b.sx, b.sy);
        world.push(b.parent.map(|p| world[p].mul(&l)).unwrap_or(l));
    }
    let mut meshes = 0;
    let mut slot_bone: HashMap<String, (usize, i64, f32)> = HashMap::new();
    for sl in arm["slot"].as_array().cloned().unwrap_or_default() {
        let bi = s(&sl, "parent").and_then(|p| idx.get(p).copied()).unwrap_or(0);
        let alpha = sl["color"].get("aM").and_then(|x| x.as_f64()).map(|a| a as f32 / 100.0).unwrap_or(1.0);
        slot_bone.insert(s(&sl, "name").unwrap_or("").to_string(), (bi, sl.get("displayIndex").and_then(|x| x.as_i64()).unwrap_or(0), alpha));
    }
    let order: Vec<String> = arm["slot"].as_array().cloned().unwrap_or_default().iter().filter_map(|x| s(x, "name").map(|n| n.to_string())).collect();
    let skin = arm["skin"].as_array().and_then(|a| a.first());
    let mut parts = vec![];
    let mut mesh = 0;
    let mut display_names: HashMap<String, Vec<String>> = HashMap::new();
    for sname in &order {
        let Some(&(bi, di, alpha)) = slot_bone.get(sname) else { continue };
        let Some(ss) = skin.and_then(|k| k["slot"].as_array()).and_then(|a| a.iter().find(|x| s(x, "name") == Some(sname.as_str()))) else { continue };
        for (i, d) in ss["display"].as_array().cloned().unwrap_or_default().iter().enumerate() {
            let ty = s(d, "type").unwrap_or("image");
            let dn = s(d, "name").unwrap_or("").to_string();
            display_names.entry(sname.clone()).or_default().push(dn.clone());
            if ty == "mesh" {
                let fl = |k: &str| -> Vec<f32> { d[k].as_array().map(|x| x.iter().filter_map(|n| n.as_f64()).map(|n| n as f32).collect()).unwrap_or_default() };
                let (vs, uvs, ws, sp) = (fl("vertices"), fl("uvs"), fl("weights"), fl("slotPose"));
                let n = uvs.len() / 2;
                if n < 3 || vs.len() < n * 2 { mesh += 1; continue; }
                let slot_m = if sp.len() == 6 { Affine::from_array([sp[0], sp[1], sp[2], sp[3], sp[4], sp[5]]) } else { Affine::IDENTITY };
                let mut owner = bi;
                if !ws.is_empty() {
                    let mut wsum: HashMap<usize, f32> = HashMap::new();
                    let mut k = 0;
                    for _ in 0..n {
                        let Some(&c) = ws.get(k) else { break };
                        k += 1;
                        for _ in 0..c as usize { if k + 1 < ws.len() + 1 { *wsum.entry(ws[k] as usize).or_default() += ws.get(k + 1).copied().unwrap_or(0.0); } k += 2; }
                    }
                    if let Some((b, _)) = wsum.into_iter().filter(|(b, _)| *b < bones.len()).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()) { owner = b; }
                }
                // الرؤوس الموزونة بإحداثيات الهيكل؛ غير الموزونة بإحداثيات عظمة الخانة.
                let to_world = |x: f32, y: f32| if ws.is_empty() { world[bi].apply(x, y) } else { slot_m.apply(x, y) };
                let inv = world[owner].invert().unwrap_or_default();
                let pts: Vec<(f32, f32, f32, f32)> = (0..n).map(|i| { let (wx, wy) = to_world(vs[2 * i], vs[2 * i + 1]); let (lx, ly) = inv.apply(wx, wy); (uvs[2 * i], uvs[2 * i + 1], lx, ly) }).collect();
                meshes += 1;
                parts.push(SPart { slot: sname.clone(), attach: dn.clone(), bone: owner, image: s(d, "path").unwrap_or(&dn).to_string(), x: 0.0, y: 0.0, rot: 0.0, w: 0.0, h: 0.0,
                    sx: 1.0, sy: 1.0, visible: i as i64 == di, alpha, mesh: Some(pts) });
                continue;
            }
            if ty != "image" { continue; }
            let t = &d["transform"];
            parts.push(SPart { slot: sname.clone(), attach: dn.clone(), bone: bi, image: s(d, "path").unwrap_or(&dn).to_string(), x: f(t, "x", 0.0), y: f(t, "y", 0.0),
                rot: f(t, "skY", 0.0), w: 0.0, h: 0.0, sx: f(t, "scX", 1.0), sy: f(t, "scY", 1.0), visible: i as i64 == di, alpha, mesh: None });
        }
    }
    if meshes > 0 { notes.push(format!("{meshes} قطعة شبكة (mesh) انستوردت كصورة مربوطة بأثقل عظمة؛ التشويه المرن داخل القطعة ما ينحسب")); }
    if mesh > 0 { notes.push(format!("{mesh} قطعة شبكة تالفة ما انستوردت")); }
    let mut iks = vec![];
    for (i, k) in arm["ik"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let (Some(&b), Some(&t)) = (s(k, "bone").and_then(|n| idx.get(n)), s(k, "target").and_then(|n| idx.get(n))) else { continue };
        let chain = k.get("chain").and_then(|c| c.as_i64()).unwrap_or(0);
        let bs = if chain >= 1 { match bones[b].parent { Some(p) => vec![p, b], None => vec![b] } } else { vec![b] };
        let bend = if k.get("bendPositive").and_then(|b| b.as_bool()).unwrap_or(true) { 1.0 } else { -1.0 };
        iks.push(SIk { bones: bs, target: t, bend, mix: f(k, "weight", 1.0), order: i as i64 });
    }
    let mut anims = vec![];
    for a in arm["animation"].as_array().cloned().unwrap_or_default() {
        let dur = f(&a, "duration", 0.0) / fps;
        let mut sa = SAnim { name: s(&a, "name").unwrap_or("حركة").to_string(), dur, bones: HashMap::new(), slots: HashMap::new() };
        // كل إطار عنده مدة (بالإطارات)؛ نحولها لأزمان بداية.
        let walk = |arr: &Value, mut each: Box<dyn FnMut(f32, &Value, bool) + '_>| {
            let mut t = 0.0f32;
            for k in arr.as_array().cloned().unwrap_or_default() {
                let step = k.get("tweenEasing").map_or(false, |e| e.is_null()) && k.get("curve").is_none();
                each(t, &k, step);
                t += f(&k, "duration", 1.0) / fps;
            }
        };
        for bt in a["bone"].as_array().cloned().unwrap_or_default() {
            let Some(&bi) = s(&bt, "name").and_then(|n| idx.get(n)) else { continue };
            let mut tl = BoneTl::default();
            walk(&bt["rotateFrame"], Box::new(|t, k, st| tl.rot.push((t, f(k, "rotate", 0.0), st))));
            walk(&bt["translateFrame"], Box::new(|t, k, st| tl.tr.push((t, f(k, "x", 0.0), f(k, "y", 0.0), st))));
            walk(&bt["scaleFrame"], Box::new(|t, k, st| tl.sc.push((t, f(k, "x", 1.0), f(k, "y", 1.0), st))));
            // صيغة DragonBones 4.x: frame بيها transform
            if tl.rot.is_empty() && tl.tr.is_empty() {
                walk(&bt["frame"], Box::new(|t, k, st| {
                    let tr = &k["transform"];
                    tl.rot.push((t, f(tr, "skY", 0.0), st));
                    tl.tr.push((t, f(tr, "x", 0.0), f(tr, "y", 0.0), st));
                    tl.sc.push((t, f(tr, "scX", 1.0), f(tr, "scY", 1.0), st));
                }));
            }
            sa.bones.insert(bi, tl);
        }
        for st in a["slot"].as_array().cloned().unwrap_or_default() {
            let sn = s(&st, "name").unwrap_or("").to_string();
            let names = display_names.get(&sn).cloned().unwrap_or_default();
            let mut ks = vec![];
            walk(&st["displayFrame"], Box::new(|t, k, _| {
                let i = k.get("value").or(k.get("displayIndex")).and_then(|x| x.as_i64()).unwrap_or(0);
                ks.push((t, if i < 0 { None } else { names.get(i as usize).cloned() }));
            }));
            if !ks.is_empty() { sa.slots.insert(sn, ks); }
        }
        anims.push(sa);
    }
    Ok(Skel { name: s(arm, "name").unwrap_or(title).to_string(), fps, bones, parts, anims, notes, iks })
}

// ───────── الصور: ملفات مفردة، أطلس Spine، أطلس DragonBones ─────────

fn crop(page: &Rgba, x: u32, y: u32, w: u32, h: u32, rotated: bool) -> Rgba {
    // rotated: مخزونة مدوّرة ٩٠° مع عقارب الساعة؛ على الصفحة تاخذ h×w.
    let mut out = Rgba { w, h, px: vec![0; (w * h * 4) as usize] };
    for v in 0..h {
        for u in 0..w {
            let (px, py) = if rotated { (x + (h - 1 - v), y + u) } else { (x + u, y + v) };
            if px >= page.w || py >= page.h { continue; }
            let si = ((py * page.w + px) * 4) as usize;
            let di = ((v * w + u) * 4) as usize;
            out.px[di..di + 4].copy_from_slice(&page.px[si..si + 4]);
        }
    }
    out
}

fn pad(img: Rgba, ow: u32, oh: u32, ox: i32, oy: i32) -> Rgba {
    if ow <= img.w && oh <= img.h { return img; }
    let mut out = Rgba { w: ow, h: oh, px: vec![0; (ow * oh * 4) as usize] };
    for y in 0..img.h {
        for x in 0..img.w {
            let (tx, ty) = (x as i32 + ox, y as i32 + oy);
            if tx < 0 || ty < 0 || tx as u32 >= ow || ty as u32 >= oh { continue; }
            let si = ((y * img.w + x) * 4) as usize;
            let di = ((ty as u32 * ow + tx as u32) * 4) as usize;
            out.px[di..di + 4].copy_from_slice(&img.px[si..si + 4]);
        }
    }
    out
}

fn find_file<'a>(files: &'a HashMap<String, Vec<u8>>, name: &str) -> Option<&'a Vec<u8>> {
    let base = name.rsplit('/').next().unwrap_or(name);
    files.get(name).or_else(|| files.iter().find(|(k, _)| k.ends_with(&format!("/{name}")) || k.rsplit('/').next() == Some(base)).map(|(_, v)| v))
}

fn nums(s: &str) -> Vec<i64> { s.split(',').filter_map(|x| x.trim().parse::<f64>().ok().map(|v| v as i64)).collect() }

/// أطلس Spine (libGDX القديم أو صيغة 4.x).
fn spine_atlas(text: &str, files: &HashMap<String, Vec<u8>>, out: &mut HashMap<String, Rgba>) {
    let mut page: Option<Rgba> = None;
    let mut new_page = true;
    let mut cur: Option<(String, HashMap<String, String>)> = None;
    let flush = |cur: &mut Option<(String, HashMap<String, String>)>, page: &Option<Rgba>, out: &mut HashMap<String, Rgba>| {
        if let (Some((name, p)), Some(pg)) = (cur.take(), page) {
            let rot = p.get("rotate").map_or(false, |r| r == "true" || r == "90");
            let (x, y, w, h) = if let Some(b) = p.get("bounds") { let n = nums(b); (n[0], n[1], n[2], n[3]) } else {
                let xy = nums(p.get("xy").map(|s| s.as_str()).unwrap_or("0,0")); let sz = nums(p.get("size").map(|s| s.as_str()).unwrap_or("0,0"));
                (xy[0], xy[1], sz[0], sz[1])
            };
            if w <= 0 || h <= 0 { return; }
            let img = crop(pg, x as u32, y as u32, w as u32, h as u32, rot);
            let (ow, oh) = p.get("orig").map(|o| { let n = nums(o); (n[0], n[1]) }).unwrap_or((w, h));
            let (ox, oy) = p.get("offset").map(|o| { let n = nums(o); (n[0], n[1]) })
                .or_else(|| p.get("offsets").map(|o| { let n = nums(o); (n[0], n[1]) })).unwrap_or((0, 0));
            // الإزاحة بالأطلس من تحت اليسار.
            let img = pad(img, ow as u32, oh as u32, ox as i32, (oh - oy - h) as i32);
            out.insert(name, img);
        }
    };
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() { flush(&mut cur, &page, out); new_page = true; continue; }
        if let Some((k, v)) = line.split_once(':') {
            if let Some((_, p)) = cur.as_mut() { p.insert(k.trim().to_string(), v.trim().to_string()); }
            continue;
        }
        if new_page {
            page = find_file(files, line).and_then(|b| decode_png(b));
            new_page = false;
            continue;
        }
        flush(&mut cur, &page, out);
        cur = Some((line.to_string(), HashMap::new()));
    }
    flush(&mut cur, &page, out);
}

fn db_atlas(tex: &Value, files: &HashMap<String, Vec<u8>>, out: &mut HashMap<String, Rgba>) {
    let Some(page) = s(tex, "imagePath").and_then(|p| find_file(files, p)).and_then(|b| decode_png(b)) else { return };
    for st in tex["SubTexture"].as_array().cloned().unwrap_or_default() {
        let (x, y, w, h) = (f(&st, "x", 0.0) as u32, f(&st, "y", 0.0) as u32, f(&st, "width", 0.0) as u32, f(&st, "height", 0.0) as u32);
        if w == 0 || h == 0 { continue; }
        let img = crop(&page, x, y, w, h, st.get("rotated").and_then(|r| r.as_bool()).unwrap_or(false));
        let img = match (st.get("frameWidth"), st.get("frameHeight")) {
            (Some(_), Some(_)) => pad(img, f(&st, "frameWidth", 0.0) as u32, f(&st, "frameHeight", 0.0) as u32, -f(&st, "frameX", 0.0) as i32, -f(&st, "frameY", 0.0) as i32),
            _ => img,
        };
        if let Some(n) = s(&st, "name") { out.insert(n.to_string(), img); }
    }
}

/// أقرب تحويل (مربعات صغرى) من بكسلات الصورة (المركز صفر) إلى رؤوس الشبكة.
fn fit_affine(m: &[(f32, f32, f32, f32)], iw: f32, ih: f32) -> Option<Affine> {
    let n = m.len() as f64;
    let (mut su, mut sv, mut sx, mut sy) = (0f64, 0f64, 0f64, 0f64);
    for &(u, v, x, y) in m { su += ((u - 0.5) * iw) as f64; sv += ((v - 0.5) * ih) as f64; sx += x as f64; sy += y as f64; }
    let (mu, mv, mx, my) = (su / n, sv / n, sx / n, sy / n);
    let (mut uu, mut uv, mut vv, mut xu, mut xv, mut yu, mut yv) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    for &(u, v, x, y) in m {
        let (du, dv) = (((u - 0.5) * iw) as f64 - mu, ((v - 0.5) * ih) as f64 - mv);
        let (dx, dy) = (x as f64 - mx, y as f64 - my);
        uu += du * du; uv += du * dv; vv += dv * dv; xu += dx * du; xv += dx * dv; yu += dy * du; yv += dy * dv;
    }
    let det = uu * vv - uv * uv;
    if det.abs() < 1e-9 { return None; }
    let a = (xu * vv - xv * uv) / det; let c = (xv * uu - xu * uv) / det;
    let b = (yu * vv - yv * uv) / det; let d = (yv * uu - yu * uv) / det;
    let e = mx - a * mu - c * mv; let f = my - b * mu - d * mv;
    Some(Affine::from_array([a as f32, b as f32, c as f32, d as f32, e as f32, f as f32]))
}

// ───────── البناء بمحرك ريشة ─────────

pub fn import(title: &str, v: &Value, files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let (sk, format) = if is_dragonbones(v) { (dragonbones(v, title)?, "DragonBones") } else { (spine(v, title)?, "Spine") };
    // الصور
    let mut images: HashMap<String, Rgba> = HashMap::new();
    for (k, b) in files {
        if k.ends_with(".atlas") || k.ends_with(".atlas.txt") { spine_atlas(&String::from_utf8_lossy(b), files, &mut images); }
        if k.ends_with(".json") {
            if let Ok(t) = serde_json::from_slice::<Value>(b) { if t.get("SubTexture").is_some() { db_atlas(&t, files, &mut images); } }
        }
    }
    let mut get = |name: &str| -> Option<Rgba> {
        if let Some(i) = images.get(name) { return Some(i.clone()); }
        let b = find_file(files, &format!("{name}.png")).or_else(|| find_file(files, &format!("images/{name}.png")))?;
        let img = decode_png(b)?;
        images.insert(name.to_string(), img.clone());
        Some(img)
    };
    let mut sk = sk;
    let mut part_imgs = vec![];
    let mut missing = vec![];
    for p in sk.parts.iter_mut() {
        if let (Some(m), Some(img)) = (&p.mesh, get(&p.image)) {
            if let Some(a) = fit_affine(m, img.w as f32, img.h as f32) {
                p.x = a.tx; p.y = a.ty;
                p.rot = a.angle().to_degrees();
                let sx = (a.a * a.a + a.b * a.b).sqrt();
                p.sx = sx;
                p.sy = a.det() / sx.max(1e-6);
            }
        }
    }
    for p in &sk.parts {
        match get(&p.image) { Some(i) => part_imgs.push(Some(i)), None => { missing.push(p.image.clone()); part_imgs.push(None) } }
    }
    if part_imgs.iter().all(|x| x.is_none()) {
        return Err(format!("ملف {format}: لكينا الهيكل ({} عظمة) بس ما لكينا صور القطع. حط ملف ‎.json‎ ويا الأطلس (‎.atlas‎ + ‎.png‎) أو مجلد الصور داخل ملف zip وافتحه.", sk.bones.len()));
    }
    // وضع الراحة بإحداثيات العالم لحساب حدود الرسمة.
    let mut world: Vec<Affine> = vec![];
    for b in &sk.bones {
        let l = Affine::trs(b.x, b.y, b.rot.to_radians(), b.sx, b.sy);
        world.push(b.parent.map(|p| world[p].mul(&l)).unwrap_or(l));
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (p, img) in sk.parts.iter().zip(&part_imgs) {
        let (Some(img), true) = (img, p.visible) else { continue };
        let (w, h) = if p.w > 0.0 { (p.w, p.h) } else { (img.w as f32, img.h as f32) };
        let m = world[p.bone].mul(&Affine::trs(p.x, p.y, p.rot.to_radians(), p.sx, p.sy));
        for (cx, cy) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            let (x, y) = m.apply(cx * w, cy * h);
            x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y);
        }
    }
    if x0 > x1 { x0 = -200.0; y0 = -200.0; x1 = 200.0; y1 = 200.0; }
    let margin = ((x1 - x0).max(y1 - y0) * 0.15).max(20.0);
    let (w, h) = (((x1 - x0) + margin * 2.0).clamp(64.0, 4096.0), ((y1 - y0) + margin * 2.0).clamp(64.0, 4096.0));
    let (ox, oy) = (margin - x0, margin - y0);
    let fps = sk.fps.round();
    let total: f32 = sk.anims.iter().map(|a| a.dur).sum::<f32>();
    let frames = ((total * fps).ceil() as u32 + sk.anims.len() as u32).max(fps as u32);
    let mut im = Imported::new(format, &sk.name, w.round() as u32, h.round() as u32, fps as u32, frames);
    im.notes = sk.notes.clone();
    if !missing.is_empty() { im.notes.push(format!("{} قطعة ما لكينا صورتها: {}", missing.len(), missing.iter().take(6).cloned().collect::<Vec<_>>().join("، "))); }
    // العظام
    let mut ids = vec![];
    for b in &sk.bones {
        let id = im.doc.alloc();
        let (x, y) = if b.parent.is_none() { (b.x + ox, b.y + oy) } else { (b.x, b.y) };
        let mut bone = Bone::new(id, &b.name, b.parent.map(|p| ids[p]), x, y, b.rot.to_radians(), b.len.max(1.0));
        bone.sx = b.sx;
        bone.sy = b.sy;
        im.doc.bones.push(bone);
        ids.push(id);
    }
    // القطع: طبقة صورة لكل قطعة، بترتيب الخانات.
    let mut layer_of: HashMap<(String, String), Id> = HashMap::new();
    let mut assets: HashMap<String, (Id, u32, u32)> = HashMap::new();
    for (p, img) in sk.parts.iter().zip(part_imgs) {
        let Some(img) = img else { continue };
        let (aid, iw, ih) = match assets.get(&p.image) {
            Some(a) => *a,
            None => { let (iw, ih) = (img.w, img.h); let a = im.add_png(&p.image, iw, ih, encode_png(&img)); assets.insert(p.image.clone(), (a, iw, ih)); (a, iw, ih) }
        };
        let (kx, ky) = if p.w > 0.0 { (p.w / iw as f32, p.h / ih as f32) } else { (1.0, 1.0) };
        let lid = im.doc.alloc();
        let mut l = Layer::new_draw(lid, &format!("{} · {}", p.slot, p.attach));
        l.kind = LayerKind::Image;
        l.cells.clear();
        l.bone = Some(ids[p.bone]);
        l.opacity = if p.visible { p.alpha } else { 0.0 };
        l.group = Some(p.slot.clone());
        l.image = Some(ImagePart { asset: aid, regions: vec![[0.0, 0.0, iw as f32, ih as f32]], region: 0, x: p.x, y: p.y, rot: p.rot.to_radians(), sx: p.sx * kx, sy: p.sy * ky, mesh: None });
        im.doc.layers.push(l);
        layer_of.insert((p.slot.clone(), p.attach.clone()), lid);
    }
    // الحركات ورا بعض.
    let mut start = 0.0f32;
    let lin = |st: bool| if st { Interp::Step } else { Interp::Linear };
    let mut tracks: HashMap<(Id, u8), Vec<Key>> = HashMap::new();
    let mut ltracks: HashMap<Id, Vec<Key>> = HashMap::new();
    for a in &sk.anims {
        let f0 = (start * fps).round();
        let fr = |t: f32| f0 + (t * fps).round();
        for (&bi, tl) in &a.bones {
            let b = &sk.bones[bi];
            let id = ids[bi];
            let (bx, by) = if b.parent.is_none() { (b.x + ox, b.y + oy) } else { (b.x, b.y) };
            let mut prev: Option<f32> = None;
            for &(t, r, st) in &tl.rot {
                // نفك الالتفاف حتى الدوران ياخذ أقصر طريق مثل المصدر.
                let mut v = b.rot + r;
                if let Some(p) = prev { while v - p > 180.0 { v -= 360.0; } while v - p < -180.0 { v += 360.0; } }
                prev = Some(v);
                tracks.entry((id, 2)).or_default().push(key(fr(t), v.to_radians(), lin(st)));
            }
            for &(t, x, y, st) in &tl.tr {
                tracks.entry((id, 0)).or_default().push(key(fr(t), bx + x, lin(st)));
                tracks.entry((id, 1)).or_default().push(key(fr(t), by + y, lin(st)));
            }
            for &(t, x, y, st) in &tl.sc {
                tracks.entry((id, 3)).or_default().push(key(fr(t), b.sx * x, lin(st)));
                tracks.entry((id, 4)).or_default().push(key(fr(t), b.sy * y, lin(st)));
            }
            // نرجع للراحة بنهاية الحركة حتى الحركة الجاية تبدي نظيفة.
            let end = fr(a.dur) + 0.0;
            for (c, rest) in [(0u8, bx), (1, by), (2, b.rot.to_radians()), (3, b.sx), (4, b.sy)] {
                if let Some(ks) = tracks.get_mut(&(id, c)) {
                    if ks.first().map_or(false, |k| k.frame > f0) { ks.push(key(f0, rest, Interp::Linear)); }
                    if ks.last().map_or(false, |k| k.frame < end) { let last = ks.last().unwrap().value; ks.push(key(end, last, Interp::Step)); }
                    ks.push(key(end + 1.0, rest, Interp::Step));
                }
            }
        }
        for (slot, ks) in &a.slots {
            for ((sl, at), lid) in &layer_of {
                if sl != slot { continue; }
                let alpha = sk.parts.iter().find(|p| &p.slot == sl && &p.attach == at).map(|p| p.alpha).unwrap_or(1.0);
                let rest = if sk.parts.iter().any(|p| &p.slot == sl && &p.attach == at && p.visible) { alpha } else { 0.0 };
                let e = ltracks.entry(*lid).or_default();
                if ks.first().map_or(true, |k| k.0 > 0.0) { e.push(key(f0, rest, Interp::Step)); }
                for (t, name) in ks { e.push(key(fr(*t), if name.as_deref() == Some(at.as_str()) { alpha } else { 0.0 }, Interp::Step)); }
                e.push(key(fr(a.dur) + 1.0, rest, Interp::Step));
            }
        }
        let a0 = f0 as u32;
        let a1 = (fr(a.dur) as u32).max(a0);
        im.doc.meta.insert(format!("anim.{}", a.name), format!("{a0}-{a1}"));
        start += a.dur + 1.0 / fps;
    }
    let chans = [Channel::X, Channel::Y, Channel::Rot, Channel::Sx, Channel::Sy];
    let mut keys: Vec<_> = tracks.into_iter().collect();
    keys.sort_by_key(|((id, c), _)| (*id, *c));
    for ((id, c), mut ks) in keys {
        ks.sort_by(|a, b| a.frame.partial_cmp(&b.frame).unwrap());
        ks.dedup_by(|a, b| a.frame == b.frame);
        im.doc.tracks.push(Track { target: Target::Bone(id), channel: chans[c as usize], keys: ks });
    }
    for (lid, mut ks) in ltracks {
        ks.sort_by(|a, b| a.frame.partial_cmp(&b.frame).unwrap());
        ks.dedup_by(|a, b| a.frame == b.frame);
        im.doc.tracks.push(Track { target: Target::Layer(lid), channel: Channel::Opacity, keys: ks });
    }
    let baked = bake_ik(&mut im.doc, &sk, &ids);
    if baked > 0 { im.notes.push(format!("{baked} قيد IK انحسب لكل إطار وانحفظ مفاتيح دوران")); }
    fit_canvas(&mut im.doc);
    im.notes.push(format!("{} عظمة، {} قطعة، {} حركة", sk.bones.len(), im.doc.layers.len(), sk.anims.len()));
    Ok(im)
}

/// يحل قيود IK لكل إطار ويكتب الناتج مفاتيح دوران، حتى الحركة تطلع مثل المصدر بدون محلل وقت التشغيل.
fn bake_ik(doc: &mut Document, sk: &Skel, ids: &[Id]) -> usize {
    let mut iks: Vec<&SIk> = sk.iks.iter().filter(|k| k.mix > 0.001).collect();
    if iks.is_empty() || sk.anims.is_empty() { return 0; }
    iks.sort_by_key(|k| k.order);
    let bi = |i: usize| doc.bone_index(ids[i]);
    let mut out: HashMap<usize, Vec<Key>> = HashMap::new();
    let pos = |m: &Affine| (m.tx, m.ty);
    for fr in 0..doc.frames {
        let mut locals = crate::anim::evaluate(doc, fr as f32).locals;
        for k in &iks {
            let Some(ti) = bi(k.target) else { continue };
            let w = crate::rig::world(doc, &locals);
            let (tx, ty) = pos(&w[ti]);
            let flip = |i: usize, w: &Vec<Affine>| -> f32 {
                doc.bones[i].parent.and_then(|p| doc.bone_index(p)).map_or(1.0, |p| w[p].det().signum())
            };
            if k.bones.len() == 1 {
                let Some(b) = bi(k.bones[0]) else { continue };
                let (ox, oy) = pos(&w[b]);
                let want = (ty - oy).atan2(tx - ox);
                let d = crate::geom::wrap_angle(want - w[b].angle()) * flip(b, &w);
                locals[b].rot += d * k.mix;
            } else {
                let (Some(p), Some(c)) = (bi(k.bones[0]), bi(k.bones[1])) else { continue };
                let (ox, oy) = pos(&w[p]);
                let (cx, cy) = pos(&w[c]);
                let (ex, ey) = w[c].apply(doc.bones[c].length, 0.0);
                let l1 = (cx - ox).hypot(cy - oy);
                let l2 = (ex - cx).hypot(ey - cy);
                if l1 < 1e-3 || l2 < 1e-3 { continue; }
                let d = (tx - ox).hypot(ty - oy).clamp((l1 - l2).abs() + 1e-3, l1 + l2 - 1e-3);
                let a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0).acos();
                // جهة الركبة: نفس جهتها بالحركة الأصلية (المفاتيح المحفوظة)، وإذا ما واضحة ناخذ اتجاه الملف.
                let cross = (tx - ox) * (cy - oy) - (ty - oy) * (cx - ox);
                let bend = if cross.abs() > l1 * d * 0.05 { cross.signum() } else { k.bend };
                let want = (ty - oy).atan2(tx - ox) + a * bend;
                let cur = (cy - oy).atan2(cx - ox);
                locals[p].rot += crate::geom::wrap_angle(want - cur) * flip(p, &w) * k.mix;
                let w = crate::rig::world(doc, &locals);
                let (cx, cy) = pos(&w[c]);
                let (ex, ey) = w[c].apply(doc.bones[c].length, 0.0);
                let d2 = crate::geom::wrap_angle((ty - cy).atan2(tx - cx) - (ey - cy).atan2(ex - cx));
                locals[c].rot += d2 * flip(c, &w) * k.mix;
            }
        }
        for k in &iks {
            for &b in &k.bones {
                let Some(i) = bi(b) else { continue };
                let e = out.entry(i).or_default();
                let mut v = locals[i].rot;
                if let Some(pk) = e.last() { while v - pk.value > std::f32::consts::PI { v -= std::f32::consts::TAU; } while v - pk.value < -std::f32::consts::PI { v += std::f32::consts::TAU; } }
                e.push(key(fr as f32, v, Interp::Linear));
            }
        }
    }
    let n = out.len();
    for (i, ks) in out {
        let id = doc.bones[i].id;
        doc.tracks.retain(|t| !(t.target == Target::Bone(id) && t.channel == Channel::Rot));
        doc.tracks.push(Track { target: Target::Bone(id), channel: Channel::Rot, keys: ks });
    }
    n
}

/// يكبّر اللوحة حتى تلم الشخصية بكل إطارات كل الحركات (مو بس وضع الراحة)، ويزيح الجذور.
fn fit_canvas(doc: &mut Document) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let step = (doc.frames / 120).max(1);
    let mut f = 0;
    while f < doc.frames {
        if let Some(b) = crate::presets::char_bounds(doc, f as f32) { x0 = x0.min(b[0]); y0 = y0.min(b[1]); x1 = x1.max(b[2]); y1 = y1.max(b[3]); }
        f += step;
    }
    if x0 > x1 { return; }
    let m = ((x1 - x0).max(y1 - y0) * 0.06).max(12.0);
    let (w, h) = ((x1 - x0 + 2.0 * m).clamp(64.0, 4096.0), (y1 - y0 + 2.0 * m).clamp(64.0, 4096.0));
    let (dx, dy) = (m - x0, m - y0);
    let roots: Vec<Id> = doc.bones.iter().filter(|b| b.parent.is_none()).map(|b| b.id).collect();
    for b in doc.bones.iter_mut().filter(|b| b.parent.is_none()) { b.x += dx; b.y += dy; }
    for t in doc.tracks.iter_mut() {
        if let Target::Bone(id) = t.target {
            if !roots.contains(&id) { continue; }
            let d = match t.channel { Channel::X => dx, Channel::Y => dy, _ => continue };
            for k in t.keys.iter_mut() { k.value += d; }
        }
    }
    doc.width = w.round() as u32;
    doc.height = h.round() as u32;
}
