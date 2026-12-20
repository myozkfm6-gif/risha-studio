//! حاوية المشروع .risha (ZIP): manifest.json + document/document.json + assets/ + journal/.
//! الحفظ ذري: نكتب ملفاً مؤقتاً، نزامنه مع القرص، ننقل القديم إلى .bak ثم نعيد التسمية.
use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Cursor, Read, Write};
use std::path::Path;

pub const FORMAT: &str = "risha";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Manifest {
    pub format: String,
    pub schema: u32,
    pub app_version: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub frames: u32,
    pub assets: usize,
}

pub struct Loaded {
    pub doc: Document,
    pub assets: HashMap<Id, Vec<u8>>,
    /// تحذيرات غير قاتلة (أصول مفقودة...).
    pub warnings: Vec<String>,
}

pub fn encode(doc: &Document, assets: &HashMap<Id, Vec<u8>>, app_version: &str) -> Result<Vec<u8>, String> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let deflate = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let manifest = Manifest {
            format: FORMAT.into(),
            schema: doc.schema,
            app_version: app_version.into(),
            name: doc.name.clone(),
            width: doc.width,
            height: doc.height,
            fps: doc.fps,
            frames: doc.frames,
            assets: doc.assets.len(),
        };
        let e = |e: zip::result::ZipError| e.to_string();
        z.start_file("manifest.json", deflate).map_err(e)?;
        z.write_all(&serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        z.start_file("document/document.json", deflate).map_err(e)?;
        z.write_all(&serde_json::to_vec(doc).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        for a in &doc.assets {
            if let Some(bytes) = assets.get(&a.id) {
                // الصور مضغوطة أصلاً
                z.start_file(format!("assets/{}.bin", a.id), stored).map_err(e)?;
                z.write_all(bytes).map_err(|e| e.to_string())?;
            }
        }
        z.start_file("journal/README.txt", deflate).map_err(e)?;
        z.write_all("journal: محجوز لسجل الاستعادة.\n".as_bytes()).map_err(|e| e.to_string())?;
        z.finish().map_err(e)?;
    }
    Ok(buf.into_inner())
}

pub fn decode(bytes: &[u8]) -> Result<Loaded, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "الملف ليس مشروع ريشة صالحاً (ZIP تالف)".to_string())?;
    let read = |z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str, limit: u64| -> Result<Vec<u8>, String> {
        let f = z.by_name(name).map_err(|_| format!("ملف ناقص داخل المشروع: {name}"))?;
        if f.size() > limit {
            return Err(format!("{name} أكبر من الحد"));
        }
        let mut v = Vec::with_capacity(f.size() as usize);
        f.take(limit).read_to_end(&mut v).map_err(|e| e.to_string())?;
        Ok(v)
    };
    let m: Manifest = serde_json::from_slice(&read(&mut z, "manifest.json", 1 << 20)?).map_err(|e| format!("manifest تالف: {e}"))?;
    if m.format != FORMAT {
        return Err("ليس ملف ريشة".into());
    }
    if m.schema > SCHEMA_VERSION {
        return Err(format!("المشروع محفوظ بنسخة أحدث (schema {}). حدّث التطبيق.", m.schema));
    }
    let doc_bytes = read(&mut z, "document/document.json", 512 << 20)?;
    let mut doc: Document = serde_json::from_slice(&doc_bytes).map_err(|e| format!("document.json تالف: {e}"))?;
    migrate(&mut doc);
    doc.validate()?;
    let mut assets = HashMap::new();
    let mut warnings = vec![];
    for a in &doc.assets {
        match read(&mut z, &format!("assets/{}.bin", a.id), 256 << 20) {
            Ok(b) => {
                assets.insert(a.id, b);
            }
            Err(_) => warnings.push(format!("الصورة «{}» مفقودة من المشروع", a.name)),
        }
    }
    Ok(Loaded { doc, assets, warnings })
}

/// ترحيل المشاريع القديمة إلى النسخة الحالية (لا يوجد غير schema 1 حالياً).
fn migrate(doc: &mut Document) {
    if doc.schema == 0 {
        doc.schema = 1;
    }
}

/// حفظ ذري إلى مسار.
pub fn save_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("risha.tmp");
    let bak = path.with_extension("risha.bak");
    {
        let mut f = std::fs::File::create(&tmp).map_err(|e| format!("تعذّر الكتابة: {e}"))?;
        f.write_all(bytes).map_err(|e| format!("تعذّر الكتابة: {e}"))?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    // تحقق قبل الاستبدال: الملف المكتوب يُقرأ بنجاح
    let check = std::fs::read(&tmp).map_err(|e| e.to_string())?;
    if let Err(e) = decode(&check) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("فشل التحقق من الحفظ: {e}"));
    }
    if path.exists() {
        let _ = std::fs::remove_file(&bak);
        std::fs::rename(path, &bak).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

/// فتح مع رجوع للنسخة الاحتياطية إن كان الملف الأساسي تالفاً.
pub fn open_with_recovery(path: &Path) -> Result<(Loaded, bool), String> {
    let primary = std::fs::read(path).map_err(|e| format!("تعذّر فتح الملف: {e}"));
    match primary.and_then(|b| decode(&b)) {
        Ok(l) => Ok((l, false)),
        Err(e) => {
            let bak = path.with_extension("risha.bak");
            match std::fs::read(&bak).map_err(|e| e.to_string()).and_then(|b| decode(&b)) {
                Ok(mut l) => {
                    l.warnings.push(format!("الملف الأساسي تالف ({e})؛ فُتحت آخر نسخة احتياطية سليمة."));
                    Ok((l, true))
                }
                Err(_) => Err(e),
            }
        }
    }
}
