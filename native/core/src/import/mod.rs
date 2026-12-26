//! محرك الاستيراد الشامل: يتعرف على صيغة الملف من محتواه (مو من اسمه فقط) ويحوّله إلى مشروع ريشة
//! بعناصره الأصلية: المسارات المتجهية تبقى خطوطاً وتعبئات، الطبقات تبقى طبقات، العظام عظاماً،
//! والإطارات إطارات. ما نخترع دعماً: الصيغة الي ما نكدر نقراها نرجع سبباً واضحاً وطريقة التصدير البديلة.

use crate::model::*;
use std::collections::HashMap;

pub mod raster;
pub mod svg;
pub mod lottie;
pub mod synfig;
pub mod skeletal;
pub mod psd;
pub mod bvh;
mod anme;
pub mod moho;
pub mod moho_back;
pub mod xfl;
pub mod fbx;
pub mod maya;
pub mod pack;

/// نتيجة الاستيراد: المستند + بيانات الصور + اسم الصيغة + ملاحظات صادقة عن أي تقريب.
pub struct Imported {
    pub doc: Document,
    pub assets: HashMap<Id, Vec<u8>>,
    pub format: &'static str,
    pub notes: Vec<String>,
    /// خطوة الزمن: كم إطار من المصدر لكل إطار بريشة (لتخفيف الملفات عالية الإطارات).
    pub step: f32,
}

impl Imported {
    pub fn new(format: &'static str, name: &str, w: u32, h: u32, fps: u32, frames: u32) -> Imported {
        let mut doc = Document::new(name, w, h, fps, frames);
        doc.layers.clear();
        Imported { doc, assets: HashMap::new(), format, notes: vec![], step: 1.0 }
    }

    pub fn add_png(&mut self, name: &str, w: u32, h: u32, png: Vec<u8>) -> Id {
        let id = self.doc.alloc();
        self.doc.assets.push(AssetRef { id, name: name.into(), mime: "image/png".into(), width: w, height: h });
        self.assets.insert(id, png);
        id
    }

    pub fn finish(mut self) -> Result<(Vec<u8>, String, Vec<String>), String> {
        if self.doc.layers.is_empty() {
            return Err("الملف ما بيه أي رسم أو طبقة نكدر نستوردها".into());
        }
        // دقة عُشر بكسل تكفي للرسم وتصغّر الملف كثير.
        let r = |v: f32| (v * 10.0).round() / 10.0;
        for l in self.doc.layers.iter_mut() {
            for c in l.cells.iter_mut() {
                for s in c.strokes.iter_mut() {
                    for p in s.points.iter_mut() { p.x = r(p.x); p.y = r(p.y); }
                    s.width = (s.width * 100.0).round() / 100.0;
                }
                // نحذف النقاط المكررة المتتالية بعد التقريب
                for s in c.strokes.iter_mut() {
                    // نحذف المكرر من النقاط ومن ربطها بالعظام سوية حتى ما يختلف العدد
                    if s.skin.as_ref().map_or(false, |k| k.len() == s.points.len()) {
                        let sk = s.skin.take().unwrap();
                        let mut np: Vec<crate::model::Pt> = Vec::with_capacity(s.points.len());
                        let mut ns: Vec<_> = Vec::with_capacity(sk.len());
                        for (p, w) in s.points.drain(..).zip(sk.into_iter()) {
                            if let Some(q) = np.last() { if q.x == p.x && q.y == p.y { continue; } }
                            np.push(p); ns.push(w);
                        }
                        s.points = np; s.skin = Some(ns);
                    } else {
                        s.points.dedup_by(|a, b| a.x == b.x && a.y == b.y);
                        if s.skin.as_ref().map_or(false, |k| k.len() != s.points.len()) { s.skin = None; }
                    }
                }
            }
        }
        for t in self.doc.tracks.iter_mut() { for k in t.keys.iter_mut() { k.value = (k.value * 1000.0).round() / 1000.0; } }
        self.doc.meta.insert("imported_format".into(), self.format.into());
        if !self.notes.is_empty() {
            self.doc.meta.insert("import_notes".into(), self.notes.join("\n"));
        }
        let bytes = crate::io::encode(&self.doc, &self.assets, "import")?;
        Ok((bytes, self.format.to_string(), self.notes))
    }
}

fn bytes_is_bin(b: &[u8]) -> bool { b.starts_with(b"Kaydara FBX Binary") }

/// الصيغ المعروفة الي ما يمكن قراءتها مباشرة، مع البديل الصادق.
fn unsupported(name: &str, b: &[u8]) -> Option<String> {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let msg = |prog: &str, how: &str| format!("ملف {prog} بصيغته الأصلية مغلق/ثنائي وما نكدر نقراه بدقة. {how}");
    if b.starts_with(b"BLENDER") || ext == "blend" {
        return Some(msg("Blender", "من Blender صدّر: File ▸ Export ▸ FBX (شخصية بعظامها، فعّل Embed Textures) أو SVG (Grease Pencil) أو Lottie، وافتحه هنا."));
    }
    match ext.as_str() {
        "moho" | "mohoproj" | "anme" | "anime" if !b.starts_with(b"PK") && !b.starts_with(b"{") && !anme::is_anme(b) && !b.starts_with(&[0x1f, 0x8b]) => Some("ملف Moho هذا تالف أو ناقص (ما بيه بداية ملف موهو ولا Anime Studio). افتحه بموهو واحفظه من جديد، وبعدها يفتح هنا بعظامه وطبقاته.".into()),
        "tnz" | "pli" | "tlv" => Some(msg("OpenToonz", "من OpenToonz صدّر المستوى كـSVG (Level ▸ Export Level) أو الإطارات PNG/GIF وافتحها هنا.")),
        "tbh" | "xstage" | "tpl" => Some(msg("Toon Boom", "من Toon Boom صدّر SVG أو PNG sequence أو GIF وافتحه هنا.")),
        "fla" if b.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) => Some(msg("Flash CS4 أو أقدم", "افتحه بـAdobe Animate واحفظه من جديد (‎.fla‎ الحديث)، وبعدها يفتح هنا برموزه وحركته.")),
        "xfl" if !b.starts_with(b"PK") => Some("ملف ‎.xfl‎ هذا مجرد مؤشر للمجلد. اضغط مجلد المشروع كله (ويا DOMDocument.xml ومجلد LIBRARY) بملف zip وافتحه هنا، أو افتح ملف ‎.fla‎.".into()),
        "mb" => Some(msg("Maya (ثنائي ‎.mb‎)", "من مايا احفظه Maya ASCII ‎(.ma)‎ أو صدّره FBX (فعّل Embed Media)، وافتحه هنا بعظامه وألوانه.")),
        "aep" => Some(msg("After Effects", "من After Effects صدّر Lottie (JSON) عبر Bodymovin وافتحه هنا.")),
        "kra" => Some(msg("Krita", "من Krita احفظ بصيغة OpenRaster ‎.ora‎ وافتحه هنا (الطبقات تبقى طبقات).")),
        "clip" => Some(msg("Clip Studio", "من Clip Studio صدّر PSD (File ▸ Export ▸ .psd) وافتحه هنا، الطبقات تبقى طبقات.")),
        "fbx" if !bytes_is_bin(b) => Some("ملف FBX نصي (ASCII). صدّره FBX ثنائي (Binary) من بلندر أو Maya وافتحه هنا، يطلع بعظامه وألوانه.".into()),
        "skel" => Some(msg("Spine (ثنائي)", "من Spine صدّر بصيغة JSON ويا الأطلس، حطهم بملف zip وافتحه هنا.")),
        "dbbin" => Some(msg("DragonBones (ثنائي)", "من DragonBones صدّر JSON ويا ‎_tex.json‎ و‎_tex.png‎ بملف zip وافتحه هنا.")),
        "mp4" | "mov" | "webm" | "mkv" | "avi" => Some("ملفات الفيديو مو مشروع رسم. صدّرها GIF أو حوّلها لإطارات PNG وافتحها هنا.".into()),
        _ => None,
    }
}

/// يحاول كل الصيغ حسب محتوى الملف.
pub fn import_any(name: &str, bytes: &[u8]) -> Result<(Vec<u8>, String, Vec<String>), String> {
    let title = name.rsplit('/').next().unwrap_or(name);
    let title = title.rsplit_once('.').map(|(a, _)| a).unwrap_or(title);
    let title = if title.is_empty() { "مستورد" } else { title };
    if let Some(m) = unsupported(name, bytes) {
        return Err(m);
    }
    // ضغط gzip (‎.sifz‎ و ‎.svgz‎)
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        use std::io::Read;
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).map_err(|e| format!("ملف مضغوط تالف: {e}"))?;
        return import_any(name.trim_end_matches('z'), &out);
    }
    if anme::is_anme(bytes) {
        return import_moho_entry(name, &HashMap::from([(name.to_string(), bytes.to_vec())])).map(|(b, t, mut n)| { n.retain(|x| !x.starts_with("من الحزمة")); (b, t, n) });
    }
    if maya::is_ma(bytes) {
        return maya::import(title, bytes, &HashMap::new())?.finish();
    }
    if fbx::is_fbx(bytes) {
        return fbx::import(title, bytes)?.finish();
    }
    if psd::is_psd(bytes) {
        return psd::import(title, bytes)?.finish();
    }
    if bytes.starts_with(b"PK") {
        return import_zip(name, title, bytes);
    }
    if bytes.starts_with(b"GIF8") {
        return raster::gif(title, bytes)?.finish();
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) || bytes.starts_with(&[0xFF, 0xD8]) || (bytes.len() > 12 && &bytes[8..12] == b"WEBP") {
        return raster::still(title, bytes)?.finish();
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    let h = head.trim_start_matches('\u{feff}').trim_start();
    if bvh::is_bvh(h) {
        return bvh::import(title, bytes)?.finish();
    }
    if h.starts_with('<') {
        if head.contains("<canvas") {
            // قارئ سينفيغ تجريبي: ملفات سينفيغ بيها صيغ قديمة كثيرة وما نطابقها بعد بدقة، فما نعتمده.
            if std::env::var("RISHA_SYNFIG_EXPERIMENTAL").is_ok() { return synfig::import(title, bytes)?.finish(); }
            return Err("ملف سينفيغ: الاستيراد المباشر لسه تجريبي بريشة. من سينفيغ صدّر: File ▸ Export ▸ Lottie (.json) أو SVG وافتح الناتج هنا، يطلع بحركته.".into());
        }
        if head.contains("<svg") {
            return svg::import(title, bytes)?.finish();
        }
        return Err("ملف XML بس مو SVG ولا Synfig".into());
    }
    if h.starts_with('{') {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| format!("JSON غير صالح: {e}"))?;
        if v.get("layers").is_some() && v.get("fr").is_some() && v.get("op").is_some() {
            return lottie::import(title, &v)?.finish();
        }
        if skeletal::is_spine(&v) || skeletal::is_dragonbones(&v) {
            return skeletal::import(title, &v, &HashMap::new())?.finish();
        }
        if moho::is_moho_json(&v) {
            let mut im = moho::import(title, &v)?;
            moho_back::keep_source(&mut im, bytes, &HashMap::new());
            return im.finish();
        }
        return Err("ملف JSON ما تعرفنا على صيغته (المدعوم: Lottie، Spine، DragonBones)".into());
    }
    Err(format!("ما تعرفنا على صيغة الملف «{name}». المدعوم: PSD، BVH، SVG، Lottie، Spine، DragonBones، OpenRaster (ora)، GIF، PNG، JPG، WebP، وملفات zip تجمعها."))
}

/// zip: إما OpenRaster، أو حزمة (Spine/DragonBones + صورها، أو إطارات PNG مرقمة).
fn import_zip(name: &str, title: &str, bytes: &[u8]) -> Result<(Vec<u8>, String, Vec<String>), String> {
    use std::io::Read;
    let mut files: HashMap<String, Vec<u8>> = HashMap::new();
    if let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
        // مشروع أكبر من الي تتحمله ذاكرة الموبايل: رسالة واضحة بدل «ما نعرف الصيغة»
        for i in 0..z.len() {
            let Ok(f) = z.by_index_raw(i) else { continue };
            if f.size() > 256 << 20 && f.name().ends_with("proj") {
                return Err(format!("المشروع الي داخل «{name}» كبير كلش ({} ميغا بعد الفك) وما تتحمله ذاكرة الموبايل. قسّمه لملفات أصغر من برنامجه الأصلي.", f.size() >> 20));
            }
        }
    }
    let read_all = |files: &mut HashMap<String, Vec<u8>>| -> Result<(), String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| format!("zip تالف: {e}"))?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| e.to_string())?;
            if f.is_dir() || f.size() > 256 << 20 {
                continue;
            }
            let mut v = Vec::new();
            f.read_to_end(&mut v).map_err(|e| e.to_string())?;
            files.insert(f.name().to_string(), v);
        }
        Ok(())
    };
    if let Err(e) = read_all(&mut files) {
        // فهرس zip تالف (يصير بملفات Animate): نقرا الملفات من رؤوسها
        files = xfl::scan_zip(bytes);
        if files.is_empty() { return Err(e); }
    }
    import_map(name, title, files)
}

/// ملفات حزمة مفكوكة (من zip أو rar) → مشروع.
fn import_map(name: &str, title: &str, files: HashMap<String, Vec<u8>>) -> Result<(Vec<u8>, String, Vec<String>), String> {
    if xfl::find_root(&files).is_some() {
        return xfl::import(title, &files)?.finish();
    }
    if files.contains_key("document/document.json") {
        return Err("هذا مشروع ريشة: افتحه من «فتح مشروع»".into());
    }
    if let Some((_, v)) = files.iter().find(|(k, _)| k.ends_with(".mohoproj") || k.ends_with(".animeproj")) {
        let j: serde_json::Value = serde_json::from_slice(v).map_err(|e| format!("مشروع موهو تالف: {e}"))?;
        let mut im = moho::import_with(title, &j, &files)?;
        moho_back::keep_source(&mut im, v, &files);
        return im.finish();
    }
    let has = |e: &[&str]| files.keys().any(|k| { let k = k.to_lowercase(); e.iter().any(|x| k.ends_with(x)) });
    if has(&[".blend"]) && !has(&[".moho", ".anime", ".anme", ".fbx", ".psd", ".json", ".svg"]) { return Err(unsupported("x.blend", b"").unwrap_or_default()); }
    // حزمة بيها ملفات موهو (‎.moho‎ مضغوطة بداخلها): ناخذ أول وحدة هنا، و import_many تفتحها كلها
    if let Some(k) = moho_entries(&files).first() {
        return import_moho_entry(k, &files);
    }
    // دمية Character Animator (‎.puppet‎ = zip بيه رسمة الدمية PSD أو AI ويا بيانات الربط)
    let is_puppet = name.to_lowercase().ends_with(".puppet");
    let mut psds: Vec<(&String, &Vec<u8>)> = files.iter().filter(|(k, v)| k.to_lowercase().ends_with(".psd") && psd::is_psd(v)).collect();
    if !psds.is_empty() && (is_puppet || !files.keys().any(|k| k.ends_with(".json") || k.ends_with(".png"))) {
        psds.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
        let mut im = psd::import(title, psds[0].1)?;
        if is_puppet {
            im.format = "Character Animator";
            im.notes.insert(0, format!("دمية Character Animator: انفتحت رسمتها ({}) بكل طبقاتها ومجموعاتها", psds[0].0.rsplit('/').next().unwrap_or(psds[0].0)));
            note(&mut im.notes, "سلوكيات الدمية (تتبع الكاميرا، الرمش، مزامنة الفم التلقائية، الدبابيس) خاصة ببرنامج أدوبي وما تنقرا. استخدم «فهم الشخصية» بريشة حتى تنبني عظامها من أسماء الطبقات");
        }
        return im.finish();
    }
    if is_puppet {
        if files.keys().any(|k| k.to_lowercase().ends_with(".ai")) {
            return Err("دمية Character Animator رسمتها بصيغة Illustrator (‎.ai‎)، وريشة ما تقرا AI. افتح الرسمة بـIllustrator وصدّرها SVG أو PSD وافتحها هنا.".into());
        }
        return Err("ملف ‎.puppet‎ ما بيه رسمة PSD نكدر نقراها".into());
    }
    if files.get("mimetype").map(|m| m.starts_with(b"image/openraster")).unwrap_or(false) || files.contains_key("stack.xml") {
        return raster::ora(title, &files)?.finish();
    }
    for (k, v) in &files {
        if k.ends_with(".json") {
            if let Ok(j) = serde_json::from_slice::<serde_json::Value>(v) {
                if skeletal::is_spine(&j) || skeletal::is_dragonbones(&j) {
                    return skeletal::import(title, &j, &files)?.finish();
                }
            }
        }
    }
    for (k, v) in &files {
        if k.ends_with(".json") {
            if let Ok(j) = serde_json::from_slice::<serde_json::Value>(v) {
                if j.get("layers").is_some() && j.get("fr").is_some() {
                    return lottie::import(title, &j)?.finish();
                }
            }
        }
    }
    for (k, v) in &files {
        if k.ends_with(".svg") {
            return svg::import(title, v)?.finish();
        }
        if k.ends_with(".sif") || k.ends_with(".sifz") {
            return import_any(k, v);
        }
    }
    let mut seq: Vec<(&String, &Vec<u8>)> = files.iter().filter(|(k, _)| k.ends_with(".png") || k.ends_with(".jpg") || k.ends_with(".jpeg")).collect();
    if !seq.is_empty() {
        seq.sort_by(|a, b| natural(a.0).cmp(&natural(b.0)));
        return raster::sequence(title, &seq.iter().map(|(_, v)| v.as_slice()).collect::<Vec<_>>())?.finish();
    }
    Err(format!("الحزمة «{name}» ما بيها صيغة نعرفها"))
}

/// ملفات موهو داخل حزمة zip (مرتبة بالاسم).
fn moho_entries(files: &HashMap<String, Vec<u8>>) -> Vec<String> {
    let mut v: Vec<String> = files.keys().filter(|k| { let l = k.to_lowercase(); l.ends_with(".moho") || l.ends_with(".anime") || l.ends_with(".anme") || l.ends_with(".mohoproj") }).cloned().collect();
    v.sort_by(|a, b| natural(a).cmp(&natural(b)).then(a.cmp(b)));
    v
}

/// يستورد ملف موهو واحد من حزمة، ويلگه صوره وأصواته من باقي ملفات الحزمة.
fn import_moho_entry(k: &str, files: &HashMap<String, Vec<u8>>) -> Result<(Vec<u8>, String, Vec<String>), String> {
    use std::io::Read;
    let title = k.rsplit('/').next().unwrap_or(k);
    let title = title.rsplit_once('.').map(|(a, _)| a).unwrap_or(title);
    let data = &files[k];
    let proj: Vec<u8> = if data.starts_with(b"PK") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(data.as_slice())).map_err(|e| format!("{k}: {e}"))?;
        let name = (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string())).find(|n| n.ends_with(".mohoproj") || n.ends_with(".animeproj"))
            .ok_or(format!("{k}: ما بيه Project.mohoproj"))?;
        let mut v = Vec::new();
        z.by_name(&name).map_err(|e| e.to_string())?.read_to_end(&mut v).map_err(|e| e.to_string())?;
        v
    } else { data.clone() };
    let old = anme::is_anme(&proj);
    let j: serde_json::Value = if old { anme::to_json(&proj).map_err(|e| format!("{k}: {e}"))? } else { serde_json::from_slice(&proj).map_err(|e| format!("{k}: مشروع موهو تالف: {e}"))? };
    let mut im = moho::import_with(title, &j, files)?;
    // الصيغة النصية ما نحتفظ بأصلها: التصدير لموهو ينبني من جديد بالصيغة الحديثة
    if old { moho_back::drop_source(&mut im); im.notes.push(format!("ملف Anime Studio قديم (صيغة {}) انقرا بعظامه وأفعاله", anme::version(&proj))); }
    else { moho_back::keep_source(&mut im, &proj, files); }
    let (b, t, mut notes) = im.finish()?;
    notes.insert(0, format!("من الحزمة: {k}"));
    Ok((b, t, notes))
}

/// مثل import_any بس الحزمة الي بيها أكثر من مشروع (مثل ملفات موهو كثيرة بـzip) ترجع كل المشاريع.
/// الملفات الي تفشل تنكتب أسبابها بملاحظات أول مشروع.
pub fn import_many(name: &str, bytes: &[u8]) -> Result<Vec<(Vec<u8>, String, Vec<String>)>, String> {
    if bytes.starts_with(b"PK") {
        if let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) {
            let names: Vec<String> = (0..z.len()).filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string())).collect();
            let has_proj = names.iter().any(|n| n.ends_with(".mohoproj") || n.ends_with(".animeproj"));
            let mohos = names.iter().filter(|n| { let l = n.to_lowercase(); l.ends_with(".moho") || l.ends_with(".anime") || l.ends_with(".anme") }).count();
            if !has_proj && mohos > 1 {
                use std::io::Read;
                let mut files: HashMap<String, Vec<u8>> = HashMap::new();
                for i in 0..z.len() {
                    let mut f = z.by_index(i).map_err(|e| e.to_string())?;
                    if f.is_dir() || f.size() > 256 << 20 { continue; }
                    let l = f.name().to_lowercase();
                    // نقرا ملفات موهو والصور والأصوات بس (الحزم بيها برامج وسكربتات كبيرة ما نحتاجها)
                    let media = [".moho", ".anime", ".anme", ".png", ".jpg", ".jpeg", ".webp", ".gif", ".wav", ".mp3", ".m4a", ".ogg", ".aac", ".aif", ".aiff", ".flac"];
                    if !media.iter().any(|e| l.ends_with(e)) { continue; }
                    let mut v = Vec::new();
                    f.read_to_end(&mut v).map_err(|e| e.to_string())?;
                    files.insert(f.name().to_string(), v);
                }
                return moho_many(&files);
            }
        }
    }
    import_any(name, bytes).map(|r| vec![r])
}

fn moho_many(files: &HashMap<String, Vec<u8>>) -> Result<Vec<(Vec<u8>, String, Vec<String>)>, String> {
    let mut out = vec![];
    let mut failed = vec![];
    for k in moho_entries(files) {
        match import_moho_entry(&k, files) {
            Ok(r) => out.push(r),
            Err(e) => failed.push(format!("{}: {e}", k.rsplit('/').next().unwrap_or(&k))),
        }
    }
    if out.is_empty() { return Err(format!("ولا ملف موهو بالحزمة انفتح: {}", failed.join(" | "))); }
    let n = out.len();
    out[0].2.insert(0, format!("الحزمة بيها {} ملف موهو: انفتح {n} كمشاريع منفصلة{}", n + failed.len(),
        if failed.is_empty() { String::new() } else { format!("، وما انفتح {}: {}", failed.len(), failed.join(" | ")) }));
    Ok(out)
}

/// نفس import_many بس من ملفات مفكوكة (RAR).
fn many_from_map(name: &str, title: &str, files: HashMap<String, Vec<u8>>) -> Result<Vec<(Vec<u8>, String, Vec<String>)>, String> {
    if !files.keys().any(|n| n.ends_with(".mohoproj") || n.ends_with(".animeproj")) && moho_entries(&files).len() > 1 { return moho_many(&files); }
    if files.len() == 1 { let (k, v) = files.iter().next().unwrap(); return import_many(k, v); }
    import_map(name, title, files).map(|r| vec![r])
}

fn natural(s: &str) -> (String, u64) {
    let digits: String = s.chars().rev().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
    (s.trim_end_matches(|c: char| !c.is_ascii_digit()).trim_end_matches(|c: char| c.is_ascii_digit()).to_string(), digits.parse().unwrap_or(0))
}

// ───── أدوات مشتركة ─────

/// ملاحظة وحدة بدون تكرار.
pub fn note(notes: &mut Vec<String>, s: &str) {
    if !notes.iter().any(|n| n == s) { notes.push(s.into()); }
}

/// يحول نقاط مسار (بعد التسطيح) إلى خط ريشة.
pub fn stroke(id: Id, pts: &[(f32, f32)], color: u32, width: f32, fill: Option<u32>, closed: bool, opacity: f32) -> Stroke {
    Stroke {
        id,
        color,
        width,
        brush: Brush::Ink,
        opacity,
        points: pts.iter().map(|&(x, y)| Pt { x, y, p: 1.0 }).collect(),
        fill,
        closed,
        skin: None,
        joints: None,
        flat_caps: false,
        gradient: None, shade: None, plus: None,
    }
}

/// منحنى بيزيه تكعيبي إلى نقاط.
pub fn cubic(out: &mut Vec<(f32, f32)>, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32)) {
    let len = ((p1.0 - p0.0).hypot(p1.1 - p0.1) + (p2.0 - p1.0).hypot(p2.1 - p1.1) + (p3.0 - p2.0).hypot(p3.1 - p2.1)).max(1.0);
    let n = ((len / 6.0) as usize).clamp(4, 48);
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        out.push((a * p0.0 + b * p1.0 + c * p2.0 + d * p3.0, a * p0.1 + b * p1.1 + c * p2.1 + d * p3.1));
    }
}

pub fn argb(r: f32, g: f32, b: f32, a: f32) -> u32 {
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (c(a) << 24) | (c(r) << 16) | (c(g) << 8) | c(b)
}

/// يقلل مفاتيح قناة مأخوذة كل إطار بخطأ محدود: أي إطار محذوف يبقى ضمن `tol` من الخط بين المفاتيح الباقية.
/// (المقارنة بالجيران وحدها تراكم الخطأ وتسطّح الحركات البطيئة.)
pub fn sparse_keys(vals: &[f32], tol: f32) -> Vec<Key> {
    let n = vals.len();
    if n == 0 { return vec![]; }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut st = vec![(0usize, n - 1)];
    while let Some((a, b)) = st.pop() {
        if b <= a + 1 { continue; }
        let (mut wi, mut we) = (a, tol);
        for i in a + 1..b {
            let l = vals[a] + (vals[b] - vals[a]) * (i - a) as f32 / (b - a) as f32;
            let e = (l - vals[i]).abs();
            if e > we || !e.is_finite() { we = e; wi = i; }
            if !e.is_finite() { break; }
        }
        if wi != a { keep[wi] = true; st.push((a, wi)); st.push((wi, b)); }
    }
    (0..n).filter(|i| keep[*i]).map(|i| key(i as f32, vals[i], Interp::Linear)).collect()
}

pub fn key(frame: f32, value: f32, interp: Interp) -> Key {
    Key { frame, value, interp }
}

#[cfg(test)]
mod sparse_tests {
    use super::sparse_keys;
    #[test]
    fn slow_motion_is_not_flattened() {
        // حركة بطيئة: الفرق بين كل إطار وجيرانه أصغر من السماح، بس الحركة كلها كبيرة
        let v: Vec<f32> = (0..400).map(|i| 40.0 * (i as f32 / 400.0 * std::f32::consts::TAU).sin()).collect();
        let ks = sparse_keys(&v, 0.02);
        assert!(ks.len() < 200, "{}", ks.len());
        for w in ks.windows(2) {
            for f in w[0].frame as usize..=w[1].frame as usize {
                let t = (f as f32 - w[0].frame) / (w[1].frame - w[0].frame);
                assert!((w[0].value + (w[1].value - w[0].value) * t - v[f]).abs() <= 0.0201);
            }
        }
        assert_eq!(sparse_keys(&[1.0, 2.0, 3.0, 4.0], 0.01).len(), 2);
        assert_eq!(sparse_keys(&[5.0], 0.01).len(), 1);
    }
}
