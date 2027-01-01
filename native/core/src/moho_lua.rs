//! تصدير لموهو عن طريق إضافة Lua: ملف بيانات نصي + السكربت. موهو نفسه ينشئ الطبقات والعظام ويحفظ ملفه،
//! فما يهم شكل ملف ‎.moho الداخلي لكل إصدار.
//!
//! البيانات من نفس حسابات `moho_bones` (الإحداثيات والزوايا والربط)، وحركة العصي تنخبز بالمفاتيح.
use crate::exchange::Exported;
use crate::model::Document;
use serde_json::Value;
use std::fmt::Write as _;
use std::io::{Read, Write};

pub const SCRIPT: &str = include_str!("risha_import.lua");

const README: &str = "إضافة استيراد ريشة لموهو (15 وما تحت)\r\n\r\n\
1. انسخ ملف scripts/tool/rs_risha_import.lua إلى مجلد السكربتات الخاص بموهو (Custom Content Folder): scripts/tool\r\n\
2. شغّل موهو من جديد. تلگاها كأداة بلوحة الأدوات (Tools): Import Risha Character\r\n\
3. افتح مشروع فاضي، شغّل الإضافة، واختار ملف character.rsm\r\n\
4. احفظ المشروع من موهو بصيغة .moho\r\n";

fn clean(s: &str) -> String { s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect() }
fn num(v: &Value) -> f64 { v.as_f64().or_else(|| v.as_bool().map(|b| b as u8 as f64)).unwrap_or(0.0) }
fn keys(ch: &Value) -> Vec<(u64, &Value)> {
    let (Some(w), Some(v)) = (ch["when"].as_array(), ch["val"].as_array()) else { return vec![] };
    w.iter().zip(v).map(|(w, v)| (w.as_u64().unwrap_or(0), v)).collect()
}
fn first(ch: &Value) -> Value { keys(ch).first().map(|k| k.1.clone()).unwrap_or(Value::Null) }
fn color(v: &Value) -> String { format!("{:.4}\t{:.4}\t{:.4}\t{:.4}", num(&v["r"]), num(&v["g"]), num(&v["b"]), num(&v["a"])) }

fn channel(o: &mut String, tag: &str, ch: &Value) {
    for (f, v) in keys(ch) {
        match v.as_object() {
            Some(_) => { let _ = writeln!(o, "{tag}\t{f}\t{:.6}\t{:.6}", num(&v["x"]), num(&v["y"])); }
            None => { let _ = writeln!(o, "{tag}\t{f}\t{:.6}", num(v)); }
        }
    }
}

fn mesh(o: &mut String, m: &Value) {
    let empty = vec![];
    let points = m["points"].as_array().unwrap_or(&empty);
    let curves = m["curves"].as_array().unwrap_or(&empty);
    for p in points {
        let at = first(&p["position"]);
        let _ = writeln!(o, "P\t{:.6}\t{:.6}\t{}\t{:.4}", num(&at["x"]), num(&at["y"]), p["parent"].as_i64().unwrap_or(-1), num(&first(&p["width"])));
        let ks = keys(&p["position"]);
        for (f, v) in ks.iter().skip(1) { let _ = writeln!(o, "PK\t{f}\t{:.6}\t{:.6}", num(&v["x"]), num(&v["y"])); }
    }
    for c in curves {
        let ids: Vec<String> = c["points"].as_array().unwrap_or(&empty).iter().map(|p| p["point"].as_u64().unwrap_or(0).to_string()).collect();
        let _ = writeln!(o, "CURVE\t{}\t{}", c["closed"].as_bool().unwrap_or(false) as u8, ids.join("\t"));
    }
    for s in m["shapes"].as_array().unwrap_or(&empty) {
        let edges = s["edges"]["curve"].as_array().unwrap_or(&empty);
        let Some(curve) = edges.first().and_then(|c| c.as_u64()) else { continue };
        let st = &s["style"];
        let _ = writeln!(o, "SHAPE\t{}\t{}\t{curve}\t{}\t{}\t{}\t{:.6}", s["has_fill"].as_bool().unwrap_or(false) as u8, s["has_outline"].as_bool().unwrap_or(false) as u8, edges.len(),
            color(&first(&st["fill_color"])), color(&first(&st["line_color"])), num(&st["line_width"]));
    }
}

fn layer(o: &mut String, l: &Value) {
    let kind = l["type"].as_str().unwrap_or("");
    let tag = match kind { "BoneLayer" => "bone", "SwitchLayer" => "switch", "GroupLayer" => "group", _ => "mesh" };
    let _ = writeln!(o, "LAYER\t{tag}\t{}\t{}\t{}\t{}", clean(l["name"].as_str().unwrap_or("")), l["visible"].as_bool().unwrap_or(true) as u8,
        l["masking"].as_i64().unwrap_or(0), l["group_mask"].as_i64().unwrap_or(0));
    channel(o, "ALPHA", &l["layer_effects"]["alpha"]);
    if tag == "bone" {
        for b in l["skeleton"]["bones"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
            let on = |k: &str| b[k].as_bool().unwrap_or(false) as u8;
            let _ = writeln!(o, "BONE\t{}\t{}\t{:.6}\t{:.6}\t{}\t{}\t{}", clean(b["name"].as_str().unwrap_or("")), b["parent"].as_i64().unwrap_or(-1), num(&b["length"]), num(&b["strength"]), on("hidden"), on("shy"), on("ignored_by_ik"));
            channel(o, "BP", &b["anim_pos"]);
            channel(o, "BA", &b["anim_angle"]);
            channel(o, "BS", &b["anim_scale"]);
        }
    }
    if tag == "mesh" { mesh(o, &l["mesh"]); }
    for c in l["layers"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) { layer(o, c); }
    if tag == "switch" { for (f, v) in keys(&l["switch_keys"]) { let _ = writeln!(o, "SWITCH\t{f}\t{}", clean(v.as_str().unwrap_or(""))); } }
    o.push_str("END\n");
}

/// ملف zip: الإضافة + بيانات الشخصية + طريقة التنصيب.
pub fn export(doc: &Document, progress: impl FnMut(f32)) -> Result<Exported, String> {
    let ex = crate::moho_bones::export_dials(doc, false, false, progress)?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&ex.bytes)).map_err(|e| e.to_string())?;
    let mut text = String::new();
    zip.by_name("Project.mohoproj").map_err(|e| e.to_string())?.read_to_string(&mut text).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let p = &v["project_data"];
    let mut o = String::from("RISHAMOHO\t1\n");
    let _ = writeln!(o, "DOC\t{}\t{}\t{}\t{}", num(&p["width"]), num(&p["height"]), num(&p["fps"]), num(&p["end_frame"]));
    for l in v["layers"].as_array().map(|a| a.as_slice()).unwrap_or(&[]) { layer(&mut o, l); }
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, data) in [("scripts/tool/rs_risha_import.lua", SCRIPT), ("character.rsm", o.as_str()), ("README.txt", README)] {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
    }
    let bytes = z.finish().map_err(|e| e.to_string())?.into_inner();
    let mut notes: Vec<String> = ex.notes.into_iter().filter(|n| !n.contains("Smart Bone") && !n.contains("العظام الذكية")).collect();
    notes.push("افتح الملف المضغوط على الحاسبة: ثبّت الإضافة بموهو، ثم استورد character.rsm (التعليمات بملف README).".into());
    notes.push("عصي التحكم ما تنتقل كعصي: نتيجتها محفوظة بالمفاتيح. ترتيب الرسم المتحرك ما ينتقل.".into());
    Ok(Exported { bytes, ext: "zip", notes, frames: ex.frames })
}
