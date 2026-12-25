//! الأرشيفات: ZIP وRAR (4 و5)، والمقسومة لأجزاء (‎.z01….zip‎ و‎.001‎ و‎.part1.rar‎ و‎.r00‎)، والأرشيف داخل أرشيف.
//! نشتغل من الملفات على القرص مو من الذاكرة، حتى الحزم الكبيرة تفتح على الأجهزة الضعيفة.

use super::*;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

type Out = Vec<(Vec<u8>, String, Vec<String>)>;
const BIG: u64 = 256 << 20;

fn low(s: &str) -> String { s.to_lowercase() }
fn ext(s: &str) -> String { s.rsplit('/').next().unwrap_or(s).rsplit_once('.').map(|x| low(x.1)).unwrap_or_default() }
fn is_image(n: &str) -> bool { matches!(ext(n).as_str(), "png" | "jpg" | "jpeg" | "webp") }
fn is_archive(n: &str) -> bool { matches!(ext(n).as_str(), "zip" | "rar") }
/// ملفات ماك المخفية وصور المعاينة ما تنحسب
fn junk(n: &str) -> bool { n.starts_with("__MACOSX/") || n.contains("/._") || n.rsplit('/').next().map_or(false, |b| b.starts_with('.')) }

fn head(p: &Path) -> Vec<u8> { let mut b = vec![0u8; 16]; let n = File::open(p).and_then(|mut f| f.read(&mut b)).unwrap_or(0); b.truncate(n); b }

/// ترتيب جزء الأرشيف المقسوم من اسمه: (النوع، الرقم). ‎.zip‎ آخر جزء.
#[derive(PartialEq, Clone, Copy, Debug)]
enum Part { Z(u32), ZipEnd, Raw(u32), RarPart(u32), RarOld(u32) }
fn part_of(name: &str) -> Option<Part> {
    let n = low(name); let e = ext(&n);
    let num = |s: &str| s.parse::<u32>().ok();
    if e.len() >= 3 && e.starts_with('z') { if let Some(k) = num(&e[1..]) { return Some(Part::Z(k)); } }
    if e.len() == 3 && e.starts_with('r') { if let Some(k) = num(&e[1..]) { return Some(Part::RarOld(k + 1)); } }
    if e.len() == 3 { if let Some(k) = num(&e) { return Some(Part::Raw(k)); } }
    if e == "rar" { let s = &n[..n.len() - 4]; if let Some(k) = s.rsplit_once(".part").and_then(|x| num(x.1)) { return Some(Part::RarPart(k)); } }
    if e == "zip" { return Some(Part::ZipEnd); }
    None
}
fn check(have: &[u32], from: u32, what: impl Fn(u32) -> String) -> Result<(), String> {
    let max = have.iter().copied().max().unwrap_or(0);
    let miss: Vec<String> = (from..=max).filter(|k| !have.contains(k)).map(what).collect();
    if miss.is_empty() { Ok(()) } else { Err(format!("الملف مقسوم وناقص منه: {}. حدد كل الأجزاء سوية وافتحها مرة وحدة", miss.join("، "))) }
}
fn u16le(b: &[u8], i: usize) -> usize { b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes(x.try_into().unwrap()) as usize) }
fn u32le(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())) }

/// نهاية فهرس zip: (مكانها بالملف، رقم القرص، قرص الفهرس)
fn zip_end(p: &Path) -> Option<(u64, usize, usize, Vec<u8>)> {
    let mut f = File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let n = len.min(66_000);
    f.seek(SeekFrom::Start(len - n)).ok()?;
    let mut b = vec![]; f.read_to_end(&mut b).ok()?;
    let i = b.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    Some((len - n + i as u64, u16le(&b, i + 4), u16le(&b, i + 6), b[i..].to_vec()))
}

/// يلصق الأجزاء بملف واحد. إذا zip مقسوم رسمياً نعدّل فهرسه حتى تصير الأماكن صحيحة بالملف الملصوق.
fn join(parts: &[PathBuf], out: &Path, zip: bool) -> Result<(), String> {
    let e = |x: std::io::Error| format!("تعذّر لصق أجزاء الملف: {x} (تأكد من المساحة الفارغة)");
    let mut starts = vec![]; let mut at = 0u64;
    {
        let mut o = File::create(out).map_err(e)?;
        for p in parts { starts.push(at); at += std::io::copy(&mut File::open(p).map_err(e)?, &mut o).map_err(e)?; }
    }
    if !zip { return Ok(()); }
    let Some((pos, disk, cd_disk, end)) = zip_end(out) else { return Err("الجزء الأخير ‎.zip‎ مو كامل أو مو من نفس الملف".into()) };
    if disk == 0 { return Ok(()); }
    if disk + 1 != parts.len() { return Err(format!("الملف مقسوم إلى {} أجزاء ووصل منها {}. حدد كل الأجزاء سوية", disk + 1, parts.len())); }
    let (size, off) = (u32le(&end, 12) as usize, u32le(&end, 16) as u64);
    let cd = starts[cd_disk.min(starts.len() - 1)] + off;
    if cd + size as u64 > pos || at > u32::MAX as u64 { return Err("فهرس الملف المقسوم تالف أو أكبر من 4 غيغا".into()); }
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(out).map_err(e)?;
    f.seek(SeekFrom::Start(cd)).map_err(e)?;
    let mut b = vec![0; size]; f.read_exact(&mut b).map_err(e)?;
    let mut i = 0;
    while i + 46 <= b.len() && &b[i..i + 4] == b"PK\x01\x02" {
        let d = u16le(&b, i + 34);
        let abs = starts.get(d).copied().unwrap_or(0) + u32le(&b, i + 42) as u64;
        b[i + 34] = 0; b[i + 35] = 0;
        b[i + 42..i + 46].copy_from_slice(&(abs as u32).to_le_bytes());
        i += 46 + u16le(&b, i + 28) + u16le(&b, i + 30) + u16le(&b, i + 32);
    }
    f.seek(SeekFrom::Start(cd)).map_err(e)?; f.write_all(&b).map_err(e)?;
    let mut n = end[..22].to_vec();
    n[4..8].fill(0); let tot = [end[10], end[11]]; n[8..10].copy_from_slice(&tot);
    n[16..20].copy_from_slice(&(cd as u32).to_le_bytes());
    f.seek(SeekFrom::Start(pos)).map_err(e)?; f.write_all(&n).map_err(e)?;
    Ok(())
}

enum Kind { Zip, Rar }
struct Arc { path: PathBuf, kind: Kind, names: Vec<(String, u64)> }

fn rar_err(e: unrar::error::UnrarError) -> String {
    use unrar::error::Code;
    match e.code {
        Code::MissingPassword | Code::BadPassword => "ملف RAR مقفول بكلمة سر. فكه بالموبايل وافتح الملف الي بداخله".into(),
        Code::BadData => "ملف RAR تالف أو تنزيله ناقص. نزّله من جديد".into(),
        Code::EOpen => "ملف RAR مقسوم وناقص منه أجزاء. حدد كل الأجزاء سوية وافتحها مرة وحدة".into(),
        c => format!("تعذّر فتح ملف RAR ({c:?})"),
    }
}

impl Arc {
    fn open(path: &Path) -> Result<Option<Arc>, String> {
        let h = head(path);
        let (kind, names) = if h.starts_with(b"Rar!") {
            let mut v = vec![];
            for e in unrar::Archive::new(path).open_for_listing().map_err(rar_err)? { let e = e.map_err(rar_err)?; if e.is_file() { v.push((e.filename.to_string_lossy().replace('\\', "/"), e.unpacked_size)); } }
            (Kind::Rar, v)
        } else if h.starts_with(b"PK") {
            let f = File::open(path).map_err(|e| e.to_string())?;
            let Ok(mut z) = zip::ZipArchive::new(std::io::BufReader::new(f)) else { return Ok(None) };
            let mut v = vec![];
            for i in 0..z.len() { if let Ok(f) = z.by_index_raw(i) { if !f.is_dir() { v.push((f.name().to_string(), f.size())); } } }
            (Kind::Zip, v)
        } else { return Ok(None) };
        Ok(Some(Arc { path: path.into(), kind, names: names.into_iter().filter(|(n, _)| !junk(n)).collect() }))
    }
    fn read(&self, want: impl Fn(&str) -> bool) -> Result<HashMap<String, Vec<u8>>, String> {
        let mut out = HashMap::new();
        match self.kind {
            Kind::Zip => {
                let f = File::open(&self.path).map_err(|e| e.to_string())?;
                let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| format!("zip تالف: {e}"))?;
                for i in 0..z.len() {
                    let mut f = z.by_index(i).map_err(|e| match e { zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") => "ملف ZIP مقفول بكلمة سر. فكه وافتح الملف الي بداخله".to_string(), e => e.to_string() })?;
                    if f.is_dir() || f.size() > BIG || junk(f.name()) || !want(f.name()) { continue; }
                    let mut v = Vec::with_capacity(f.size() as usize);
                    f.read_to_end(&mut v).map_err(|e| format!("{}: {e}", f.name()))?;
                    out.insert(f.name().to_string(), v);
                }
            }
            Kind::Rar => {
                let mut a = unrar::Archive::new(&self.path).open_for_processing().map_err(rar_err)?;
                while let Some(h) = a.read_header().map_err(rar_err)? {
                    let n = h.entry().filename.to_string_lossy().replace('\\', "/");
                    a = if h.entry().is_file() && h.entry().unpacked_size <= BIG && !junk(&n) && want(&n) {
                        let (d, r) = h.read().map_err(rar_err)?; out.insert(n, d); r
                    } else { h.skip().map_err(rar_err)? };
                }
            }
        }
        Ok(out)
    }
    /// يطلّع ملف واحد للقرص (للأرشيف الداخلي الكبير)
    fn extract(&self, name: &str, to: &Path) -> Result<(), String> {
        match self.kind {
            Kind::Zip => {
                let f = File::open(&self.path).map_err(|e| e.to_string())?;
                let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())?;
                let mut f = z.by_name(name).map_err(|e| e.to_string())?;
                std::io::copy(&mut f, &mut File::create(to).map_err(|e| e.to_string())?).map_err(|e| format!("{name}: {e}"))?;
            }
            Kind::Rar => {
                let mut a = unrar::Archive::new(&self.path).open_for_processing().map_err(rar_err)?;
                while let Some(h) = a.read_header().map_err(rar_err)? {
                    if h.entry().filename.to_string_lossy().replace('\\', "/") == name { h.extract_to(to).map_err(rar_err)?; return Ok(()); }
                    a = h.skip().map_err(rar_err)?;
                }
            }
        }
        Ok(())
    }
}

/// صور مجسم 3D الي ما تخص اللون (خشونة، معدن، نتوء، إضاءة): ما نقراها حتى نوفر ذاكرة.
fn is_data_map(n: &str) -> bool {
    let b = low(n.rsplit('/').next().unwrap_or(n));
    ["normal", "rough", "metal", "height", "displac", "specular", "gloss", "_ao", "occlusion", "bump", "opacity"].iter().any(|k| b.contains(k))
}

fn board_or_seq(title: &str, files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let mut v: Vec<(&String, &Vec<u8>)> = files.iter().filter(|(k, _)| is_image(k)).collect();
    v.sort_by(|a, b| natural(a.0).cmp(&natural(b.0)).then(a.0.cmp(b.0)));
    // إطارات حركة: نفس الاسم ويا أرقام مختلفة، ونفس الحجم
    let stem = |n: &str| natural(&n.rsplit_once('.').map_or(n.to_string(), |x| x.0.to_string())).0;
    if v.len() > 1 && v.iter().all(|x| stem(x.0) == stem(v[0].0)) {
        if let Ok(im) = raster::sequence(title, &v.iter().map(|x| x.1.as_slice()).collect::<Vec<_>>()) { return Ok(im); }
    }
    if v.len() == 1 { return raster::still(title, v[0].1); }
    raster::board(title, &v.iter().map(|x| (x.0.rsplit('/').next().unwrap_or(x.0), x.1.as_slice())).collect::<Vec<_>>())
}

fn open_one(name: &str, path: &Path, tmp: &Path, depth: usize) -> Result<Out, String> {
    let whole = || std::fs::read(path).map_err(|e| format!("تعذّر قراءة الملف: {e}"));
    let Some(a) = Arc::open(path)? else {
        let h = head(path);
        if h.starts_with(b"7z\xBC\xAF") { return Err("ملف 7z ما تفتحه ريشة. فكه بالموبايل، وافتح الملف الي بداخله أو اضغطه ZIP".into()); }
        return import_many(name, &whole()?);
    };
    let title = name.rsplit('/').next().unwrap_or(name); let title = title.rsplit_once('.').map_or(title, |x| x.0);
    // مجسمات ثلاثية الأبعاد (مايا / FBX) ويا صورها
    let three: Vec<&(String, u64)> = { let mut v: Vec<_> = a.names.iter().filter(|(n, _)| matches!(ext(n).as_str(), "ma" | "fbx")).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); v };
    let known = |n: &str| matches!(ext(n).as_str(), "moho" | "mohoproj" | "anme" | "anime" | "animeproj" | "psd" | "json" | "svg" | "sif" | "sifz" | "ora" | "xml" | "fla" | "xfl" | "gif" | "bvh" | "risha") || n == "mimetype";
    if !three.is_empty() && !a.names.iter().any(|(n, _)| matches!(ext(n).as_str(), "moho" | "mohoproj" | "psd" | "xfl")) {
        let files = a.read(|n| matches!(ext(n).as_str(), "ma" | "fbx") || (is_image(n) && !is_data_map(n)))?;
        let (mut out, mut errs) = (vec![], vec![]);
        for (n, _) in three {
            let Some(b) = files.get(n) else { errs.push(format!("{n}: أكبر من 256 ميغا")); continue };
            let t = n.rsplit('/').next().unwrap_or(n); let t = t.rsplit_once('.').map_or(t, |x| x.0);
            let r = if maya::is_ma(b) { maya::import(t, b, &files) } else if fbx::is_fbx(b) { fbx::import_with(t, b, &files) } else { Err(unsupported(n, b).unwrap_or("ما تعرفنا على الملف".into())) };
            match r.and_then(|im| im.finish()) { Ok(mut r) => { r.2.insert(0, format!("من الحزمة: {n}")); out.push(r) } Err(e) => errs.push(format!("{}: {e}", n.rsplit('/').next().unwrap_or(n))) }
        }
        return if out.is_empty() { Err(errs.join(" | ")) } else { Ok(out) };
    }
    let nested: Vec<&(String, u64)> = a.names.iter().filter(|(n, _)| is_archive(n) || (depth < 3 && part_of(n).is_some())).collect();
    if !a.names.iter().any(|(n, _)| known(n)) {
        // مشروع بلندر ويا صوره وأدواته: السبب الحقيقي هو صيغة ‎.blend‎، مو الصور الي وياه
        if let Some((n, _)) = a.names.iter().find(|(n, _)| ext(n) == "blend") { return Err(format!("داخل الحزمة ملف {}. {}", n.rsplit('/').next().unwrap_or(n), unsupported(n, b"").unwrap_or_default())); }
        if !nested.is_empty() && depth < 3 {
            let dir = tmp.join(format!("n{depth}_{}", std::fs::read_dir(tmp).map(|d| d.count()).unwrap_or(0)));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let mut list = vec![];
            for (i, (n, _)) in nested.iter().enumerate() {
                // اسم آمن من عدنا: ما نستعمل مسار مكتوب داخل الأرشيف
                let e = ext(n); let b = n.rsplit('/').next().unwrap_or(n).to_string();
                let to = dir.join(format!("{i}.{}", if e.chars().all(|c| c.is_ascii_alphanumeric()) { e } else { "bin".into() }));
                a.extract(n, &to)?; list.push((b, to));
            }
            let r = open_group(&list, &dir, depth + 1);
            let _ = std::fs::remove_dir_all(&dir);
            return r;
        }
        if a.names.iter().any(|(n, _)| is_image(n)) {
            return board_or_seq(title, &a.read(is_image)?)?.finish().map(|r| vec![r]);
        }
        if let Some((n, _)) = a.names.iter().find(|(n, _)| unsupported(n, b"").is_some()) { return Err(format!("داخل الحزمة ملف {}. {}", n.rsplit('/').next().unwrap_or(n), unsupported(n, b"").unwrap())); }
        let mut kinds: Vec<String> = a.names.iter().map(|x| ext(&x.0)).filter(|e| !e.is_empty()).collect(); kinds.sort(); kinds.dedup(); kinds.truncate(8);
        return Err(format!("الحزمة انفتحت بس ما بيها ملف تعرفه ريشة (الي بيها: {})", if kinds.is_empty() { "فارغة".into() } else { kinds.join("، ") }));
    }
    match a.kind { Kind::Zip => import_many(name, &whole()?), Kind::Rar => { let f = a.read(|_| true)?; many_from_map(name, title, f) } }
}

fn open_group(files: &[(String, PathBuf)], tmp: &Path, depth: usize) -> Result<Out, String> {
    let parts: Vec<Option<Part>> = files.iter().map(|f| part_of(&f.0)).collect();
    let pick = |f: &dyn Fn(Part) -> Option<u32>| -> Vec<(u32, PathBuf)> { let mut v: Vec<_> = parts.iter().zip(files).filter_map(|(p, x)| p.and_then(|p| f(p)).map(|k| (k, x.1.clone()))).collect(); v.sort(); v.dedup_by_key(|x| x.0); v };
    let z = pick(&|p| if let Part::Z(k) = p { Some(k) } else { None });
    let raw = pick(&|p| if let Part::Raw(k) = p { Some(k) } else { None });
    let rp = pick(&|p| if let Part::RarPart(k) = p { Some(k) } else { None });
    let ro = pick(&|p| if let Part::RarOld(k) = p { Some(k) } else { None });
    let title = |i: usize| files[i].0.clone();
    let nums = |v: &Vec<(u32, PathBuf)>| v.iter().map(|x| x.0).collect::<Vec<_>>();
    let mut used = vec![false; files.len()];
    let mut jobs: Vec<(String, PathBuf)> = vec![];
    if !z.is_empty() {
        let Some(end) = parts.iter().position(|p| *p == Some(Part::ZipEnd)) else { return Err("هذا جزء من ملف مقسوم. حدد كل الأجزاء سوية (‎.z01 ‎.z02 …‎ وآخرها ‎.zip‎) وافتحها مرة وحدة".into()) };
        check(&nums(&z), 1, |k| format!("z{k:02}"))?;
        let mut v: Vec<PathBuf> = z.iter().map(|x| x.1.clone()).collect(); v.push(files[end].1.clone());
        let out = tmp.join("joined.zip"); join(&v, &out, true)?;
        jobs.push((title(end), out));
        for (i, p) in parts.iter().enumerate() { if matches!(p, Some(Part::Z(_))) || i == end { used[i] = true; } }
    }
    if !raw.is_empty() {
        let from = raw[0].0.min(1); check(&nums(&raw), from, |k| format!("{k:03}"))?;
        let out = tmp.join("joined.bin"); join(&raw.iter().map(|x| x.1.clone()).collect::<Vec<_>>(), &out, false)?;
        let i = parts.iter().position(|p| matches!(p, Some(Part::Raw(_)))).unwrap();
        let n = title(i); jobs.push((n.rsplit_once('.').map_or(n.clone(), |x| x.0.to_string()), out));
        for (i, p) in parts.iter().enumerate() { if matches!(p, Some(Part::Raw(_))) { used[i] = true; } }
    }
    // RAR المقسوم: مكتبة الفك تلگه الأجزاء بأساميها، فنرتبها بمجلد واحد
    if !rp.is_empty() || !ro.is_empty() {
        let dir = tmp.join("vol"); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let mv = |from: &Path, to: PathBuf| std::fs::hard_link(from, &to).or_else(|_| std::fs::copy(from, &to).map(|_| ())).map_err(|e| e.to_string());
        if !rp.is_empty() {
            check(&nums(&rp), 1, |k| format!("part{k}"))?;
            for (k, p) in &rp { mv(p, dir.join(format!("v.part{k:03}.rar")))?; }
            let i = parts.iter().position(|p| matches!(p, Some(Part::RarPart(_)))).unwrap();
            jobs.push((title(i), dir.join("v.part001.rar")));
        } else {
            let Some(i) = files.iter().position(|f| low(&f.0).ends_with(".rar")) else { return Err("ناقص الجزء الأول ‎.rar‎. حدد كل الأجزاء سوية".into()) };
            check(&nums(&ro), 1, |k| format!("r{:02}", k - 1))?;
            mv(&files[i].1, dir.join("v.rar"))?; for (k, p) in &ro { mv(p, dir.join(format!("v.r{:02}", k - 1)))?; }
            used[i] = true; jobs.push((title(i), dir.join("v.rar")));
        }
        for (i, p) in parts.iter().enumerate() { if matches!(p, Some(Part::RarPart(_) | Part::RarOld(_))) { used[i] = true; } }
    }
    let rest: Vec<&(String, PathBuf)> = files.iter().enumerate().filter(|(i, _)| !used[*i]).map(|x| x.1).collect();
    // كم صورة سوية = لوحة وحدة
    if jobs.is_empty() && rest.len() > 1 && rest.iter().all(|f| is_image(&f.0)) {
        let mut m = HashMap::new(); for f in &rest { m.insert(f.0.clone(), std::fs::read(&f.1).map_err(|e| e.to_string())?); }
        return board_or_seq("صور مرجعية", &m)?.finish().map(|r| vec![r]);
    }
    for f in rest {
        if part_of(&f.0) == Some(Part::ZipEnd) { if let Some((_, d, _, _)) = zip_end(&f.1) { if d > 0 { return Err(format!("هذا آخر جزء من ملف مقسوم إلى {} أجزاء. حدد كل الأجزاء سوية وافتحها مرة وحدة", d + 1)); } } }
        jobs.push(f.clone());
    }
    let n = jobs.len();
    let (mut out, mut errs): (Out, Vec<String>) = (vec![], vec![]);
    for (name, p) in jobs {
        match open_one(&name, &p, tmp, depth) {
            Ok(mut v) => {
                let short = name.rsplit_once('.').map_or(name.as_str(), |x| x.0).to_string();
                if n > 1 && v.len() == 1 && !v[0].2.iter().any(|x| x.starts_with("من الحزمة: ")) { v[0].2.insert(0, format!("من الحزمة: {short}")); }
                out.extend(v)
            }
            Err(e) => errs.push(if n > 1 { format!("{name}: {e}") } else { e }),
        }
    }
    if out.is_empty() { return Err(errs.join("\n")); }
    if !errs.is_empty() { out[0].2.push(format!("ما انفتح: {}", errs.join(" | "))); }
    Ok(out)
}

/// يستورد ملفاً أو أكثر من القرص (الأسماء الأصلية ويا مساراتها). `tmp` مجلد مؤقت نكتب بيه وننظفه.
pub fn import_paths(files: &[(String, PathBuf)], tmp: &Path) -> Result<Out, String> {
    let work = tmp.join("risha_unpack");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("تعذّر تجهيز مجلد مؤقت: {e}"))?;
    let r = open_group(files, &work, 0);
    let _ = std::fs::remove_dir_all(&work);
    r
}
