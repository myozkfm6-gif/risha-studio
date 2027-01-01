//! قارئ الملفات: كل صيغة تتحول لنفس الوصف (قطع بأسمائها وخاماتها وصورها وعظامها)، وبعدها تصير مجسمات.
use crate::math::*;
use crate::mesh::Mesh;
use crate::paint::{Material, SLOTS};
use std::collections::HashMap;

pub type Files = Vec<(String, Vec<u8>)>;
type R<T> = Result<T, String>;
const MAX_TRIS: usize = 3_000_000;

/// مصفوفة 3×4 بالصفوف
pub type M = [[f32; 4]; 3];
pub const ONE: M = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]];
/// Z للأعلى ← Y للأعلى
pub const Z_UP: M = [[1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, -1.0, 0.0, 0.0]];

pub fn mm(a: &M, b: &M) -> M {
    let mut o = [[0.0; 4]; 3];
    for i in 0..3 {
        for j in 0..4 {
            o[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum::<f32>() + if j == 3 { a[i][3] } else { 0.0 };
        }
    }
    o
}
pub fn ap(m: &M, p: V3) -> V3 {
    [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])
}
fn det(m: &M) -> f32 {
    let c = |j: usize| [m[0][j], m[1][j], m[2][j]];
    dot(c(0), cross(c(1), c(2)))
}
/// معكوس المصفوفة (للربط بالعظام)
fn inv(m: &M) -> M {
    let d = det(m);
    if d.abs() < 1e-20 {
        return ONE;
    }
    let c = |j: usize| [m[0][j], m[1][j], m[2][j]];
    let r = [cross(c(1), c(2)), cross(c(2), c(0)), cross(c(0), c(1))].map(|v| mul(v, 1.0 / d));
    let t = [m[0][3], m[1][3], m[2][3]];
    [0, 1, 2].map(|i| [r[i][0], r[i][1], r[i][2], -dot(r[i], t)])
}
pub fn shift(t: V3) -> M {
    let mut m = ONE;
    for i in 0..3 { m[i][3] = t[i]; }
    m
}
pub fn scale(s: V3) -> M {
    let mut m = ONE;
    for i in 0..3 { m[i][i] = s[i]; }
    m
}
/// تدوير حول محور بالراديان
pub fn spin(axis: V3, a: f32) -> M {
    let n = len(axis);
    if n < 1e-9 { return ONE; }
    let [x, y, z] = mul(axis, 1.0 / n);
    let (s, c) = a.sin_cos();
    let t = 1.0 - c;
    [[t * x * x + c, t * x * y - s * z, t * x * z + s * y, 0.0], [t * x * y + s * z, t * y * y + c, t * y * z - s * x, 0.0], [t * x * z - s * y, t * y * z + s * x, t * z * z + c, 0.0]]
}
pub fn quat(q: [f32; 4]) -> M {
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if n < 1e-9 { return ONE; }
    let [x, y, z, w] = q.map(|v| v / n);
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w), 0.0],
     [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), 0.0],
     [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y), 0.0]]
}
/// 16 رقم عمود بعد عمود
fn cols(v: &[f32]) -> M {
    let mut m = ONE;
    if v.len() >= 16 { for i in 0..3 { for j in 0..4 { m[i][j] = v[j * 4 + i]; } } }
    m
}

#[derive(Clone)]
pub struct Mat { pub name: String, pub color: V3, pub metal: f32, pub rough: f32, pub glow: V3, pub alpha: f32, pub image: Option<usize> }
impl Mat {
    pub fn new(name: &str, color: V3) -> Mat { Mat { name: name.into(), color, metal: 0.0, rough: 0.6, glow: [0.0; 3], alpha: 1.0, image: None } }
}
#[derive(Clone)]
pub struct Img { pub w: usize, pub h: usize, pub px: Vec<u8> }

#[derive(Clone, Default)]
pub struct Piece {
    pub name: String,
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    /// لكل زاوية مثلث (v=0 جوه)، أو فارغ
    pub uv: Vec<[f32; 2]>,
    /// لكل رأس، أو فارغ
    pub color: Vec<V3>,
    /// خامة كل مثلث (أو فارغ)
    pub mat: Vec<u32>,
    pub groups: Vec<(String, Vec<f32>)>,
}
impl Piece {
    fn named(name: &str) -> Piece { Piece { name: name.into(), ..Default::default() } }
    /// وجه بأي عدد زوايا
    pub fn face(&mut self, v: &[u32], uv: &[[f32; 2]], mat: Option<u32>) {
        let mut add = |a: usize, b: usize, c: usize| {
            self.tris.push([v[a], v[b], v[c]]);
            if uv.len() == v.len() { self.uv.extend([uv[a], uv[b], uv[c]]); } else { self.uv.extend([[f32::NAN; 2]; 3]); }
            self.mat.push(mat.unwrap_or(u32::MAX));
        };
        if v.len() == 4 || v.len() == 3 || v.len() > 64 || v.iter().any(|&i| i as usize >= self.pos.len()) {
            for k in 2..v.len() { add(0, k - 1, k); }
        } else if v.len() > 4 {
            // مضلع ممكن يكون مقعر
            let ring: Vec<V3> = v.iter().map(|&i| self.pos[i as usize]).collect();
            let ids: Vec<u32> = (0..v.len() as u32).collect();
            let mut out = vec![];
            crate::blend::triangulate(&ring, &ids, &mut out);
            for t in out { add(t[0] as usize, t[1] as usize, t[2] as usize); }
        }
    }
    pub fn place(&mut self, m: &M) {
        for p in &mut self.pos { *p = ap(m, *p); }
        if det(m) < 0.0 {
            for t in &mut self.tris { t.swap(1, 2); }
            for c in self.uv.chunks_exact_mut(3) { c.swap(1, 2); }
        }
    }
}

#[derive(Default)]
pub struct Pack {
    pub pieces: Vec<Piece>,
    pub mats: Vec<Mat>,
    pub images: Vec<Img>,
    /// اسم، رأس، أب
    pub bones: Vec<(String, V3, Option<usize>)>,
}
impl Pack {
    fn mat(&mut self, name: &str) -> u32 {
        match self.mats.iter().position(|m| m.name == name) { Some(i) => i as u32, None => { self.mats.push(Mat::new(name, [0.8; 3])); self.mats.len() as u32 - 1 } }
    }
    fn image(&mut self, files: &Files, name: &str) -> Option<usize> {
        let img = decode_image(find_file(files, name)?)?;
        self.images.push(img);
        Some(self.images.len() - 1)
    }
}

/// يلكى الملف بالاسم (بدون المسار وبدون فرق الحروف)
fn find_file<'a>(files: &'a Files, name: &str) -> Option<&'a [u8]> {
    let base = |s: &str| unescape_url(s).replace('\\', "/").rsplit('/').next().unwrap_or("").trim().to_lowercase();
    let want = base(name);
    if want.is_empty() { return None; }
    let stem = |s: &str| s.rsplit_once('.').map_or(s.to_string(), |x| x.0.to_string());
    files.iter().find(|f| base(&f.0) == want).or_else(|| files.iter().find(|f| stem(&base(&f.0)) == stem(&want) && is_image(&f.0))).map(|f| &f.1[..])
}
pub fn beside<'a>(files: &'a Files, name: &str) -> Option<&'a [u8]> { find_file(files, name) }
pub fn quat_wxyz(q: [f32; 4]) -> M { quat([q[1], q[2], q[3], q[0]]) }
fn is_image(n: &str) -> bool { let n = n.to_lowercase(); [".png", ".jpg", ".jpeg", ".tga", ".bmp", ".webp", ".gif"].iter().any(|e| n.ends_with(e)) }
fn unescape_url(s: &str) -> String {
    let b = s.as_bytes(); let mut o = Vec::new(); let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' { if let Some(v) = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(v); i += 3; continue; } }
        o.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

pub fn decode_image(data: &[u8]) -> Option<Img> {
    let mut r = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
    if r.format().is_none() { r.set_format(image::ImageFormat::Tga); }
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(8192); lim.max_image_height = Some(8192); lim.max_alloc = Some(300 << 20);
    r.limits(lim);
    let im = r.decode().ok()?;
    // أكبر من 2048 ما نحتاجه
    let im = if im.width().max(im.height()) > 2048 { im.thumbnail(2048, 2048) } else { im };
    let im = im.to_rgba8();
    Some(Img { w: im.width() as usize, h: im.height() as usize, px: im.into_raw() })
}

/// يحط صورة بمربع (x0,y0,n) من نسيج بعرض to، بمعدل المساحة إذا تصغر. السطر الأول جوه.
fn blit(out: &mut [u8], to: usize, x0: usize, y0: usize, n: usize, im: &Img) {
    for y in 0..n {
        let (sy0, sy1) = ((n - 1 - y) * im.h / n, ((n - y) * im.h / n).max((n - 1 - y) * im.h / n + 1).min(im.h));
        for x in 0..n {
            let (sx0, sx1) = (x * im.w / n, ((x + 1) * im.w / n).max(x * im.w / n + 1).min(im.w));
            let mut s = [0u32; 4]; let mut k = 0;
            for sy in sy0..sy1 { for sx in sx0..sx1 { let p = &im.px[(sy * im.w + sx) * 4..]; for c in 0..4 { s[c] += p[c] as u32; } k += 1; } }
            let at = ((y0 + y) * to + x0 + x) * 4;
            for c in 0..4 { out[at + c] = (s[c] / k.max(1)) as u8; }
        }
    }
}

/// يحول القطعة لمجسم: يلحم الرؤوس المتطابقة ويركب الخامات والصور. `most` أكبر ضلع للنسيج. يرجع أوزان العظام المرتبة.
#[allow(clippy::type_complexity)]
pub fn build(p: &Piece, mats: &[Mat], images: &[Img], most: usize, weld: bool) -> Option<(Mesh, Vec<(String, Vec<f32>)>)> {
    let n = p.pos.len() as u32;
    if p.tris.is_empty() || p.pos.iter().flatten().any(|c| !c.is_finite()) { return None; }
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for q in &p.pos { for i in 0..3 { lo[i] = lo[i].min(q[i]); hi[i] = hi[i].max(q[i]); } }
    let cell = (dist(lo, hi) * 1e-6).max(1e-12);
    let mut map: HashMap<[i64; 3], u32> = HashMap::with_capacity(p.pos.len());
    let (mut pos, mut from) = (Vec::new(), Vec::new());
    let remap: Vec<u32> = if !weld { pos = p.pos.clone(); from = (0..pos.len()).collect(); (0..n).collect() } else { p.pos.iter().enumerate().map(|(i, q)| *map.entry([0, 1, 2].map(|k| ((q[k] - lo[k]) / cell).round() as i64)).or_insert_with(|| { pos.push(*q); from.push(i); pos.len() as u32 - 1 })).collect() };
    let (mut tris, mut keep) = (Vec::with_capacity(p.tris.len()), Vec::with_capacity(p.tris.len()));
    for (f, t) in p.tris.iter().enumerate() {
        if t.iter().any(|&v| v >= n) { continue; }
        let t = t.map(|v| remap[v as usize]);
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] { tris.push(t); keep.push(f); }
    }
    if tris.is_empty() { return None; }
    let mut m = Mesh::new(pos, tris);
    if p.color.len() == p.pos.len() { m.paint.colors = from.iter().map(|&i| p.color[i].map(|c| c.clamp(0.0, 1.0))).collect(); }
    let groups = p.groups.iter().filter(|g| g.1.len() == p.pos.len()).map(|g| (g.0.clone(), from.iter().map(|&i| g.1[i]).collect())).collect();
    // الخامات المستعملة
    let none = u32::MAX;
    let of = |f: usize| p.mat.get(f).copied().filter(|&k| (k as usize) < mats.len()).unwrap_or(none);
    let mut used: Vec<u32> = vec![];
    for &f in &keep { let k = of(f); if !used.contains(&k) { used.push(k); if used.len() > 4096 { break; } } }
    let plain = Mat::new("", if m.paint.colors.is_empty() { [0.8; 3] } else { [1.0; 3] });
    let mat = |k: u32| mats.get(k as usize).unwrap_or(&plain);
    let has_uv = p.uv.len() == p.tris.len() * 3;
    let image = |k: u32| mat(k).image.filter(|&i| has_uv && i < images.len());
    let pics: Vec<usize> = { let mut v = vec![]; for &k in &used { if let Some(i) = image(k) { if !v.contains(&i) { v.push(i); } } } v };
    let flat = used.iter().any(|&k| image(k).is_none());
    let many = used.len() > SLOTS;
    let paint = |c: &Mat, color: V3| { let mut o = Material { color, emission: c.glow, glow: if c.glow.iter().any(|&g| g > 0.01) { 1.0 } else { 0.0 }, ..Material::default() }; o.extra[0] = c.rough.clamp(0.04, 1.0); o.extra[1] = c.metal.clamp(0.0, 1.0); o.extra[12] = c.alpha.clamp(0.05, 1.0); o };
    if !many {
        m.paint.materials = used.iter().map(|&k| paint(mat(k), mat(k).color)).collect();
        if used.len() > 1 { m.paint.slot = keep.iter().map(|&f| used.iter().position(|&k| k == of(f)).unwrap_or(0) as u8).collect(); }
    } else {
        m.paint.materials = vec![paint(&plain, [1.0; 3])];
    }
    // الألوان الكثيرة أو الصور المتعددة تنجمع بنسيج واحد مقسوم مربعات
    let tiles = pics.len() + usize::from(flat && (many || !pics.is_empty()));
    if tiles > 0 {
        let grid = (tiles as f32).sqrt().ceil() as usize;
        let biggest = pics.iter().map(|&i| images[i].w.max(images[i].h)).max().unwrap_or(256) * grid;
        let to = [256, 512, 1024, 2048].into_iter().find(|&s| s >= biggest).unwrap_or(2048).min(most);
        let n = to / grid;
        let mut tex = vec![255u8; to * to * 4];
        for (k, &i) in pics.iter().enumerate() { blit(&mut tex, to, k % grid * n, k / grid * n, n, &images[i]); }
        // آخر مربع: لون لكل خامة بدون صورة
        let side = (used.len() as f32).sqrt().ceil().max(1.0) as usize;
        let step = (n / side).max(1);
        let spot = |k: usize| { let t = tiles - 1; (t % grid * n + (k % side * step + step / 2).min(n - 1), t / grid * n + (k / side * step + step / 2).min(n - 1)) };
        if flat && many {
            for (k, &u) in used.iter().enumerate().filter(|x| image(*x.1).is_none()) {
                let (cx, cy) = spot(k); let c = mat(u).color;
                for y in cy - (step / 2).min(cy)..(cy + step.div_ceil(2)).min(to) { for x in cx - (step / 2).min(cx)..(cx + step.div_ceil(2)).min(to) { for j in 0..3 { tex[(y * to + x) * 4 + j] = (c[j].clamp(0.0, 1.0) * 255.0) as u8; } } }
            }
        }
        m.paint.uv = Vec::with_capacity(keep.len() * 3);
        for &f in &keep {
            let k = of(f);
            match image(k) {
                Some(i) => {
                    let c = [0, 1, 2].map(|j| p.uv[f * 3 + j].map(|v| if v.is_finite() { v } else { 0.0 }));
                    let base = [0, 1].map(|a| c.iter().map(|u| u[a]).fold(f32::MAX, f32::min));
                    let base = base.map(|b| (b + 1e-4).floor());
                    let t = pics.iter().position(|&x| x == i).unwrap_or(0);
                    for u in c {
                        let q = [u[0] - base[0], u[1] - base[1]];
                        m.paint.uv.push(if grid == 1 { q } else { let pad = 0.5 / n as f32; [((t % grid) as f32 + q[0].clamp(pad, 1.0 - pad)) / grid as f32 * (n * grid) as f32 / to as f32, ((t / grid) as f32 + q[1].clamp(pad, 1.0 - pad)) / grid as f32 * (n * grid) as f32 / to as f32] });
                    }
                }
                None => { let (x, y) = spot(used.iter().position(|&x| x == k).unwrap_or(0)); m.paint.uv.extend([[(x as f32 + 0.5) / to as f32, (y as f32 + 0.5) / to as f32]; 3]); }
            }
        }
        m.paint.texture = tex;
    } else if has_uv && keep.iter().all(|&f| p.uv[f * 3].iter().all(|v| v.is_finite())) {
        m.paint.uv = keep.iter().flat_map(|&f| [p.uv[f * 3], p.uv[f * 3 + 1], p.uv[f * 3 + 2]]).collect();
    }
    Some((m, groups))
}

// ───── أرشيف zip و gzip ─────
pub fn unzip(data: &[u8]) -> R<Files> {
    let bad = || "ملف zip تالف".to_string();
    let u16a = |i: usize| data.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let u32a = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let end = (data.len().saturating_sub(65_557)..data.len().saturating_sub(21)).rev().find(|&i| data[i..].starts_with(b"PK\x05\x06")).ok_or_else(bad)?;
    let (count, mut at) = (u16a(end + 10).ok_or_else(bad)?, u32a(end + 16).ok_or_else(bad)?);
    let mut out = vec![]; let mut budget = 512usize << 20;
    for _ in 0..count.min(4000) {
        if !data.get(at..).is_some_and(|d| d.starts_with(b"PK\x01\x02")) { return Err(bad()); }
        let (method, packed, size) = (u16a(at + 10).ok_or_else(bad)?, u32a(at + 20).ok_or_else(bad)?, u32a(at + 24).ok_or_else(bad)?);
        let (nl, xl, cl, head) = (u16a(at + 28).ok_or_else(bad)?, u16a(at + 30).ok_or_else(bad)?, u16a(at + 32).ok_or_else(bad)?, u32a(at + 42).ok_or_else(bad)?);
        let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + nl).ok_or_else(bad)?).into_owned();
        at += 46 + nl + xl + cl;
        if name.ends_with('/') || name.contains("__MACOSX") { continue; }
        let start = head + 30 + u16a(head + 26).ok_or_else(bad)? + u16a(head + 28).ok_or_else(bad)?;
        let raw = data.get(start..start.checked_add(packed).ok_or_else(bad)?).ok_or_else(bad)?;
        budget = budget.checked_sub(size).ok_or("الملف المضغوط كبير كلش")?;
        let body = match method { 0 => raw.to_vec(), 8 => miniz_oxide::inflate::decompress_to_vec_with_limit(raw, size).map_err(|_| bad())?, _ => continue };
        out.push((name, body));
    }
    Ok(out)
}
pub fn gunzip(d: &[u8]) -> Option<Vec<u8>> {
    let flags = *d.get(3)?; let mut at = 10;
    if flags & 4 != 0 { at += 2 + u16::from_le_bytes([*d.get(at)?, *d.get(at + 1)?]) as usize; }
    for bit in [8, 16] { if flags & bit != 0 { at += d.get(at..)?.iter().position(|&b| b == 0)? + 1; } }
    if flags & 2 != 0 { at += 2; }
    miniz_oxide::inflate::decompress_to_vec_with_limit(d.get(at..)?, 512 << 20).ok()
}

/// ترتيب الأفضلية إذا الأرشيف بيه أكثر من صيغة
pub const KINDS: [&str; 24] = ["glb", "gltf", "fbx", "blend", "dae", "obj", "usdz", "usda", "usd", "usdc", "3mf", "ply", "stl", "x3d", "wrl", "3ds", "lwo", "ac", "x", "vox", "off", "amf", "dxf", "md2"];

pub fn ext(name: &str) -> String { name.rsplit_once('.').map_or(String::new(), |x| x.1.to_lowercase()) }

/// النوع من الامتداد، وإذا ما معروف فمن محتوى الملف
fn sniff(name: &str, d: &[u8]) -> String {
    let e = ext(name);
    let known = ["glb", "gltf", "fbx", "dae", "obj", "usdz", "usda", "usd", "usdc", "3mf", "ply", "stl", "x3d", "wrl", "vrml", "3ds", "lwo", "ac", "x", "vox", "off", "amf", "dxf", "md2", "md3", "smd", "zip", "gz"];
    let head = String::from_utf8_lossy(&d[..d.len().min(600)]).into_owned();
    let t = head.trim_start_matches('\u{feff}').trim_start();
    let magic = if d.starts_with(b"glTF") { "glb" } else if d.starts_with(b"Kaydara FBX") { "fbx" } else if d.starts_with(b"ply") { "ply" } else if d.starts_with(b"VOX ") { "vox" } else if d.starts_with(b"PXR-USDC") { "usdc" }
        else if t.starts_with("#usda") { "usda" } else if t.starts_with("#VRML") { "wrl" } else if d.starts_with(b"AC3D") { "ac" } else if d.starts_with(b"xof ") { "x" } else if d.starts_with(b"IDP2") { "md2" } else if d.starts_with(b"IDP3") { "md3" }
        else if d.starts_with(b"FORM") && d.get(8..12) == Some(b"LWO2") { "lwo" } else if d.starts_with(&[0x1f, 0x8b]) { "gz" } else if d.starts_with(b"PK\x03\x04") { if e == "3mf" || e == "usdz" || e == "amf" { return e; } "zip" } else if t.contains("<COLLADA") { "dae" } else if t.contains("<X3D") { "x3d" } else if t.starts_with("OFF") || t.starts_with("COFF") { "off" } else { "" };
    if !magic.is_empty() { return magic.into(); }
    if known.contains(&e.as_str()) { return e; }
    if t.starts_with('{') && t.contains("asset") { return "gltf".into(); }
    if t.starts_with("solid") || (d.len() > 84 && 84 + u32::from_le_bytes([d[80], d[81], d[82], d[83]]) as usize * 50 == d.len()) { return "stl".into(); }
    if d.starts_with(&[0x4d, 0x4d]) { return "3ds".into(); }
    if t.lines().any(|l| l.starts_with("v ")) { return "obj".into(); }
    e
}

/// يقرا الملف ويرجع محتواه الموحد. `files` ملفات جنبه (خامات وصور).
pub fn read(name: &str, data: &[u8], files: &Files) -> R<Pack> {
    let kind = sniff(name, data);
    let text = || String::from_utf8_lossy(data);
    let pack = match kind.as_str() {
        "glb" | "gltf" => gltf(data, files)?,
        "obj" => obj(&text(), files)?,
        "ply" => ply(data, files)?,
        "off" => off(&text())?,
        "3mf" => threemf(&unzip(data)?)?,
        "amf" => if data.starts_with(b"PK") { let f = unzip(data)?; amf(&String::from_utf8_lossy(&f.first().ok_or("ملف AMF فارغ")?.1))? } else { amf(&text())? },
        "dae" => dae(&text(), files)?,
        "x3d" => x3d(&xml(&text())?, files)?,
        "wrl" | "vrml" => x3d(&vrml(&text())?, files)?,
        "vox" => vox(data)?,
        "3ds" => tds(data, files)?,
        "dxf" => dxf(&text())?,
        "md2" => md2(data, files)?,
        "md3" => md3(data, files)?,
        "smd" => smd(&text(), files)?,
        "ac" => ac3d(&text(), files)?,
        "x" => xfile(data, files)?,
        "lwo" => lwo(data)?,
        "fbx" => crate::fbx::read(data, files)?,
        "usda" | "usd" | "usdc" | "usdz" => crate::usd::read(data, files)?,
        "gz" => { let body = gunzip(data).ok_or("ملف gz تالف")?; return read(name.trim_end_matches(".gz"), &body, files); }
        "zip" => return archive(unzip(data)?),
        "stl" => { let m = crate::io::from_stl(data)?; Pack { pieces: vec![Piece { name: stem(name), pos: m.pos, tris: m.tris, ..Default::default() }], ..Default::default() } }
        "stp" | "step" | "igs" | "iges" | "sldprt" => return Err("ملفات الهندسة (STEP/IGES) معادلات مو مجسم. صدّرها STL أو OBJ من برنامجها".into()),
        "max" | "ma" | "mb" | "c4d" | "ztl" | "skp" => return Err("هالصيغة مقفولة ببرنامجها. صدّرها FBX أو OBJ منه وافتحها هنا".into()),
        _ => return Err("ما عرفت نوع الملف. جرّب: BLEND و GLB و GLTF و FBX و OBJ و DAE و USDZ و STL و PLY و 3MF و 3DS و VOX و X3D و WRL و OFF و AMF و DXF و LWO و X و AC و MD2 و MD3 و SMD و ZIP".into()),
    };
    let tris: usize = pack.pieces.iter().map(|p| p.tris.len()).sum();
    if tris == 0 { return Err("الملف ما بيه أوجه".into()); }
    if tris > MAX_TRIS { return Err(format!("المجسم بيه {tris} وجه، أكبر من طاقة التلفون")); }
    Ok(pack)
}

fn stem(n: &str) -> String { let b = n.rsplit(['/', '\\']).next().unwrap_or(n); b.rsplit_once('.').map_or(b, |x| x.0).to_string() }

/// أحسن ملف داخل الأرشيف، والباقي خامات وصور
pub fn best(files: &Files) -> Option<usize> {
    files.iter().enumerate().filter_map(|(i, f)| KINDS.iter().position(|k| *k == ext(&f.0)).map(|r| (r, usize::MAX - f.1.len(), i))).min().map(|x| x.2)
}
fn archive(mut files: Files) -> R<Pack> {
    // zip جوّه zip (مواقع التنزيل تسويها)
    if best(&files).is_none() { if let Some(i) = files.iter().position(|f| ext(&f.0) == "zip") { let inner = files.swap_remove(i).1; files.extend(unzip(&inner)?); } }
    let i = best(&files).ok_or("الملف المضغوط ما بيه مجسم أعرفه")?;
    let (name, body) = files.swap_remove(i);
    read(&name, &body, &files)
}

// ───── أدوات القراءة ─────
fn nums(s: &str) -> Vec<f32> { s.split(|c: char| c.is_whitespace() || c == ',').filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect() }
fn v3(v: &[f32]) -> Option<V3> { (v.len() >= 3).then(|| [v[0], v[1], v[2]]) }
fn threes(v: &[f32]) -> Vec<V3> { v.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() }
pub fn srgb(c: f32) -> f32 { let c = c.clamp(0.0, 1.0); if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 } }

fn base64(s: &str) -> Vec<u8> {
    let (mut out, mut acc, mut bits) = (vec![], 0u32, 0);
    for c in s.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        acc = acc << 6 | v as u32; bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; }
    }
    out
}

pub struct Xml { pub name: String, pub attrs: Vec<(String, String)>, pub text: String, pub kids: Vec<Xml> }
impl Xml {
    fn new(name: &str) -> Xml { Xml { name: name.into(), attrs: vec![], text: String::new(), kids: vec![] } }
    pub fn get(&self, k: &str) -> &str { self.attrs.iter().find(|a| a.0 == k).map_or("", |a| &a.1) }
    pub fn kid(&self, n: &str) -> Option<&Xml> { self.kids.iter().find(|k| k.name == n) }
    pub fn all<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Xml> + 'a { self.kids.iter().filter(move |k| k.name == n) }
    /// أول واحد بالاسم بأي عمق
    pub fn find(&self, n: &str) -> Option<&Xml> { if self.name == n { return Some(self); } self.kids.iter().find_map(|k| k.find(n)) }
    pub fn every<'a>(&'a self, n: &str, out: &mut Vec<&'a Xml>) { if self.name == n { out.push(self); } for k in &self.kids { k.every(n, out); } }
}
/// قارئ XML بسيط: أسماء بدون بادئات، وعمق محدود
pub fn xml(s: &str) -> R<Xml> {
    let clean = |t: &str| if t.contains('&') { t.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&") } else { t.to_string() };
    let local = |t: &str| t.rsplit(':').next().unwrap_or(t).to_string();
    let mut stack = vec![Xml::new("")]; let mut i = 0;
    while let Some(k) = s[i..].find('<') {
        let t = s[i..i + k].trim();
        if !t.is_empty() { stack.last_mut().unwrap().text.push_str(&clean(t)); }
        i += k;
        let rest = &s[i..];
        if rest.starts_with("<!--") { i += rest.find("-->").ok_or("XML تالف")? + 3; continue; }
        if rest.starts_with("<![CDATA[") { let e = rest.find("]]>").ok_or("XML تالف")?; stack.last_mut().unwrap().text.push_str(&rest[9..e]); i += e + 3; continue; }
        if rest.starts_with("<?") || rest.starts_with("<!") { i += rest.find('>').ok_or("XML تالف")? + 1; continue; }
        // نهاية الوسم، مع تجاهل > جوه علامات التنصيص
        let (mut q, mut e) = (0u8, None);
        for (j, &c) in rest.as_bytes().iter().enumerate() { if q != 0 { if c == q { q = 0; } } else if c == b'"' || c == b'\'' { q = c; } else if c == b'>' { e = Some(j); break; } }
        let e = e.ok_or("XML تالف")?; let tag = &rest[1..e]; i += e + 1;
        if tag.starts_with('/') { if stack.len() > 1 { let k = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(k); } continue; }
        let (tag, closed) = tag.strip_suffix('/').map_or((tag, false), |t| (t, true));
        let cut = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
        let mut x = Xml::new(&local(&tag[..cut])); let mut a = &tag[cut..];
        while let Some(eq) = a.find('=') {
            let key = local(a[..eq].trim()); let v = a[eq + 1..].trim_start();
            let Some(qc) = v.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
            let Some(end) = v[1..].find(qc) else { break };
            x.attrs.push((key, clean(&v[1..1 + end]))); a = &v[end + 2..];
        }
        if closed { stack.last_mut().unwrap().kids.push(x); } else { if stack.len() > 400 { return Err("XML عميق كلش".into()); } stack.push(x); }
    }
    while stack.len() > 1 { let k = stack.pop().unwrap(); stack.last_mut().unwrap().kids.push(k); }
    Ok(stack.pop().unwrap())
}

// ───── glTF ─────
fn gltf(data: &[u8], files: &Files) -> R<Pack> {
    use serde_json::Value;
    let bad = || "ملف glTF تالف".to_string();
    let word = |i: usize| data.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (doc, glued): (Value, &[u8]) = if data.starts_with(b"glTF") {
        let jl = word(12).ok_or_else(bad)?;
        (serde_json::from_slice(data.get(20..20usize.checked_add(jl).ok_or_else(bad)?).ok_or_else(bad)?).map_err(|_| bad())?, data.get(28 + jl..).unwrap_or(&[]))
    } else { (serde_json::from_slice(data).map_err(|_| bad())?, &[]) };
    for e in doc["extensionsRequired"].as_array().into_iter().flatten().filter_map(|e| e.as_str()) {
        if e.contains("draco") || e.contains("meshopt") { return Err("المجسم مضغوط بـDraco/meshopt. نزّل نسخته العادية، أو افتحه ببلندر وصدّره GLB بدون ضغط".into()); }
    }
    let uri = |u: &str| -> Option<Vec<u8>> { if let Some(d) = u.strip_prefix("data:") { Some(base64(&d[d.find(',')? + 1..])) } else { find_file(files, u).map(|b| b.to_vec()) } };
    let mut buffers: Vec<Vec<u8>> = vec![];
    for (i, b) in doc["buffers"].as_array().into_iter().flatten().enumerate() {
        match b["uri"].as_str() { Some(u) => buffers.push(uri(u).ok_or("ملف glTF ناقصه ملف ‎.bin. اختار كل الملفات سوية، أو ملف zip")?), None => buffers.push(if i == 0 { glued.to_vec() } else { vec![] }) }
    }
    let view = |i: usize| -> Option<(&[u8], Option<usize>)> { let v = &doc["bufferViews"][i]; let s = v["byteOffset"].as_u64().unwrap_or(0) as usize; Some((buffers.get(v["buffer"].as_u64()? as usize)?.get(s..s.checked_add(v["byteLength"].as_u64()? as usize)?)?, v["byteStride"].as_u64().map(|s| s as usize))) };
    let read = |acc: &Value| -> Option<(Vec<f32>, usize)> {
        let a = &doc["accessors"][acc.as_u64()? as usize];
        let n = match a["type"].as_str()? { "SCALAR" => 1, "VEC2" => 2, "VEC3" => 3, "VEC4" => 4, "MAT4" => 16, _ => return None };
        let count = a["count"].as_u64()? as usize;
        let unit = a["normalized"].as_bool().unwrap_or(false);
        let load = |bytes: &[u8], stride: Option<usize>, kind: u64, n: usize, count: usize, out: &mut Vec<f32>| -> Option<()> {
            let size = match kind { 5120 | 5121 => 1, 5122 | 5123 => 2, 5125 | 5126 => 4, _ => return None };
            let stride = stride.filter(|s| *s > 0).unwrap_or(size * n);
            if count.checked_mul(size)? > bytes.len() { return None; }
            for i in 0..count { for c in 0..n {
                let at = i * stride + c * size; let b = bytes.get(at..at + size)?;
                out.push(match kind { 5120 => { let v = b[0] as i8 as f32; if unit { (v / 127.0).max(-1.0) } else { v } } 5121 => if unit { b[0] as f32 / 255.0 } else { b[0] as f32 },
                    5122 => { let v = i16::from_le_bytes([b[0], b[1]]) as f32; if unit { (v / 32767.0).max(-1.0) } else { v } } 5123 => { let v = u16::from_le_bytes([b[0], b[1]]) as f32; if unit { v / 65535.0 } else { v } }
                    5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) });
            } }
            Some(())
        };
        let kind = a["componentType"].as_u64()?; let mut out = vec![];
        match a["bufferView"].as_u64() { Some(v) => { let (b, s) = view(v as usize)?; load(b.get(a["byteOffset"].as_u64().unwrap_or(0) as usize..)?, s, kind, n, count, &mut out)?; } None => { if count.checked_mul(n)? > 12_000_000 { return None; } out = vec![0.0; count * n]; } }
        let sp = &a["sparse"];
        if let Some(k) = sp["count"].as_u64() {
            let (mut ids, mut vals) = (vec![], vec![]);
            load(view(sp["indices"]["bufferView"].as_u64()? as usize)?.0.get(sp["indices"]["byteOffset"].as_u64().unwrap_or(0) as usize..)?, None, sp["indices"]["componentType"].as_u64()?, 1, k as usize, &mut ids)?;
            load(view(sp["values"]["bufferView"].as_u64()? as usize)?.0.get(sp["values"]["byteOffset"].as_u64().unwrap_or(0) as usize..)?, None, kind, n, k as usize, &mut vals)?;
            for (j, id) in ids.iter().enumerate() { for c in 0..n { *out.get_mut(*id as usize * n + c)? = vals[j * n + c]; } }
        }
        Some((out, n))
    };
    // فهارس أكبر من 16 مليون ما تنحفظ بالكسري؛ نقراها صحيحة
    let index = |acc: &Value| -> Option<Vec<u32>> {
        let a = &doc["accessors"][acc.as_u64()? as usize]; let (b, _) = view(a["bufferView"].as_u64()? as usize)?; let b = b.get(a["byteOffset"].as_u64().unwrap_or(0) as usize..)?; let n = a["count"].as_u64()? as usize;
        Some(match a["componentType"].as_u64()? { 5121 => b.get(..n)?.iter().map(|&x| x as u32).collect(), 5123 => b.get(..n.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect(), 5125 => b.get(..n.checked_mul(4)?)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect(), _ => return None })
    };
    let mut pack = Pack::default();
    let mut shots: HashMap<usize, Option<usize>> = HashMap::new();
    for m in doc["materials"].as_array().into_iter().flatten() {
        let pbr = &m["pbrMetallicRoughness"]; let old = &m["extensions"]["KHR_materials_pbrSpecularGlossiness"];
        let f = |v: &Value, d: [f32; 4]| [0, 1, 2, 3].map(|i| v[i].as_f64().map_or(d[i], |x| x as f32));
        let c = f(if old.is_object() { &old["diffuseFactor"] } else { &pbr["baseColorFactor"] }, [1.0; 4]);
        let mut o = Mat::new(m["name"].as_str().unwrap_or(""), [0, 1, 2].map(|i| srgb(c[i])));
        o.metal = if old.is_object() { 0.0 } else { pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32 * if pbr["metallicRoughnessTexture"].is_object() { 0.3 } else { 1.0 } };
        o.rough = if old.is_object() { 1.0 - old["glossinessFactor"].as_f64().unwrap_or(1.0) as f32 } else { pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32 };
        o.alpha = if m["alphaMode"].as_str() == Some("BLEND") { c[3] } else { 1.0 };
        if !m["emissiveTexture"].is_object() { o.glow = { let g = f(&m["emissiveFactor"], [0.0; 4]); [srgb(g[0]), srgb(g[1]), srgb(g[2])] }; }
        let t = if old.is_object() { &old["diffuseTexture"]["index"] } else { &pbr["baseColorTexture"]["index"] };
        if let Some(src) = t.as_u64().and_then(|t| { let t = &doc["textures"][t as usize]; t["source"].as_u64().or_else(|| t["extensions"]["EXT_texture_webp"]["source"].as_u64()) }) {
            o.image = *shots.entry(src as usize).or_insert_with(|| {
                let im = &doc["images"][src as usize];
                let d = match im["bufferView"].as_u64() { Some(v) => view(v as usize)?.0.to_vec(), None => uri(im["uri"].as_str()?)? };
                pack.images.push(decode_image(&d)?); Some(pack.images.len() - 1)
            });
        }
        pack.mats.push(o);
    }
    let nodes = doc["nodes"].as_array().cloned().unwrap_or_default();
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() { for c in n["children"].as_array().into_iter().flatten().filter_map(|c| c.as_u64()) { if let Some(p) = parent.get_mut(c as usize) { *p = Some(i); } } }
    let arr = |v: &Value, n: usize| -> Option<Vec<f32>> { let a = v.as_array()?; (a.len() >= n).then(|| a.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect()) };
    let local = |n: &Value| match arr(&n["matrix"], 16) { Some(m) => cols(&m), None => { let t = arr(&n["translation"], 3).map_or([0.0; 3], |v| [v[0], v[1], v[2]]); let s = arr(&n["scale"], 3).map_or([1.0; 3], |v| [v[0], v[1], v[2]]); let r = arr(&n["rotation"], 4).map_or([0.0, 0.0, 0.0, 1.0], |v| [v[0], v[1], v[2], v[3]]); mm(&mm(&shift(t), &quat(r)), &scale(s)) } };
    let world = |mut i: usize| { let mut m = local(&nodes[i]); let mut d = 0; while let (Some(p), true) = (parent[i], d < 256) { m = mm(&local(&nodes[p]), &m); i = p; d += 1; } m };
    let label = |i: usize| nodes[i]["name"].as_str().map_or_else(|| format!("عظم {i}"), |s| s.to_string());
    // العظام: كل مفاصل الجلود بمكانها وقت الربط
    let mut bone_of: HashMap<usize, usize> = HashMap::new();
    for s in doc["skins"].as_array().into_iter().flatten() {
        let bind = read(&s["inverseBindMatrices"]).filter(|b| b.1 == 16).map(|b| b.0);
        for (k, j) in s["joints"].as_array().into_iter().flatten().filter_map(|j| j.as_u64()).map(|j| j as usize).enumerate().filter(|j| j.1 < nodes.len()) {
            if bone_of.contains_key(&j) || pack.bones.len() >= 1024 { continue; }
            let w = bind.as_ref().and_then(|b| b.get(k * 16..k * 16 + 16)).map_or_else(|| world(j), |b| inv(&cols(b)));
            bone_of.insert(j, pack.bones.len()); pack.bones.push((label(j), [w[0][3], w[1][3], w[2][3]], None));
        }
    }
    for (&j, &b) in &bone_of { let mut at = parent[j]; let mut d = 0; while let (Some(p), true) = (at, d < 256) { if let Some(&q) = bone_of.get(&p) { pack.bones[b].2 = Some(q); break; } at = parent[p]; d += 1; } }
    // المشهد الافتراضي بس (إذا موجود)
    let mut live = vec![doc["scenes"].as_array().is_none_or(|s| s.is_empty()); nodes.len()];
    let mut stack: Vec<usize> = doc["scenes"][doc["scene"].as_u64().unwrap_or(0) as usize]["nodes"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).map(|v| v as usize).collect();
    while let Some(i) = stack.pop() { if i < nodes.len() && !live[i] { live[i] = true; stack.extend(nodes[i]["children"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).map(|v| v as usize)); } }
    for (ni, node) in nodes.iter().enumerate().filter(|x| live[x.0]) {
        let Some(mi) = node["mesh"].as_u64() else { continue };
        let mesh = &doc["meshes"][mi as usize];
        let mut p = Piece::named(node["name"].as_str().or(mesh["name"].as_str()).unwrap_or("مستورد"));
        let joints: Vec<usize> = node["skin"].as_u64().map_or(vec![], |s| doc["skins"][s as usize]["joints"].as_array().into_iter().flatten().filter_map(|j| bone_of.get(&(j.as_u64()? as usize)).copied()).collect());
        let mut colored = false;
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            let mode = prim["mode"].as_u64().unwrap_or(4);
            if !(4..=6).contains(&mode) { continue; }
            if prim["extensions"]["KHR_draco_mesh_compression"].is_object() && prim["attributes"]["POSITION"].as_u64().is_none_or(|a| doc["accessors"][a as usize]["bufferView"].is_null()) { return Err("المجسم مضغوط بـDraco. نزّل نسخته العادية".into()); }
            let at = &prim["attributes"]; let (v, 3) = read(&at["POSITION"]).ok_or_else(bad)? else { return Err(bad()) };
            let base = p.pos.len() as u32; let v = threes(&v); let n = v.len() as u32; p.pos.extend(&v);
            let idx = if prim["indices"].is_null() { (0..n).collect() } else { index(&prim["indices"]).ok_or_else(bad)? };
            if idx.iter().any(|&i| i >= n) { return Err(bad()); }
            let uv = read(&at["TEXCOORD_0"]).filter(|u| u.1 == 2).map(|u| u.0);
            let list: Vec<[u32; 3]> = match mode { 4 => idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), 5 => idx.windows(3).enumerate().map(|(k, t)| if k % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] }).collect(), _ => (2..idx.len()).map(|k| [idx[0], idx[k - 1], idx[k]]).collect() };
            for t in &list { for &i in t { p.uv.push(uv.as_ref().and_then(|u| u.get(i as usize * 2..i as usize * 2 + 2)).map_or([f32::NAN; 2], |u| [u[0], 1.0 - u[1]])); } }
            p.mat.extend(std::iter::repeat_n(prim["material"].as_u64().map_or(u32::MAX, |m| m as u32), list.len()));
            p.tris.extend(list.iter().map(|t| t.map(|i| i + base)));
            match read(&at["COLOR_0"]) { Some((c, k)) if k >= 3 => { colored = true; p.color.extend(c.chunks_exact(k).map(|c| [srgb(c[0]), srgb(c[1]), srgb(c[2])])); } _ => {} }
            p.color.resize(p.pos.len(), [1.0; 3]);
            if !joints.is_empty() {
                for s in 0..4 { if let (Some((j, 4)), Some((w, 4))) = (read(&at[format!("JOINTS_{s}")]), read(&at[format!("WEIGHTS_{s}")])) {
                    for (k, (j, w)) in j.iter().zip(&w).enumerate().filter(|x| *x.1.1 > 0.0) {
                        let Some(&b) = joints.get(*j as usize) else { continue }; let name = &pack.bones[b].0;
                        let g = match p.groups.iter().position(|g| &g.0 == name) { Some(g) => g, None => { p.groups.push((name.clone(), vec![])); p.groups.len() - 1 } };
                        let g = &mut p.groups[g].1; g.resize(p.pos.len(), 0.0); if let Some(x) = g.get_mut(base as usize + k / 4) { *x += w; }
                    }
                } }
            }
        }
        let n = p.pos.len(); for g in &mut p.groups { g.1.resize(n, 0.0); }
        if !colored { p.color.clear(); }
        // المجسم المربوط بعظام مكانه من العظام مو من عقدته
        if joints.is_empty() { p.place(&world(ni)); }
        pack.pieces.push(p);
    }
    Ok(pack)
}

// ───── OBJ + MTL ─────
fn obj(text: &str, files: &Files) -> R<Pack> {
    let mut pack = Pack::default();
    let (mut pos, mut tex, mut col): (Vec<V3>, Vec<[f32; 2]>, Vec<V3>) = Default::default();
    let mut cur = Piece::named("مستورد"); let mut map: HashMap<u32, u32> = HashMap::new(); let mut mat = None; let by_object = text.lines().any(|l| l.starts_with("o "));
    let joined; let text = if text.contains("\\\n") || text.contains("\\\r\n") { joined = text.replace("\\\r\n", " ").replace("\\\n", " "); &joined } else { text };
    for line in text.lines() {
        let line = line.trim(); let (w, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match w {
            "v" => { let v = nums(rest); pos.push(v3(&v).ok_or("سطر رأس ناقص")?); if v.len() >= 6 { col.resize(pos.len() - 1, [1.0; 3]); let c = [v[v.len() - 3], v[v.len() - 2], v[v.len() - 1]]; col.push(if c.iter().any(|x| *x > 1.0) { mul(c, 1.0 / 255.0) } else { c }); } }
            "vt" => { let v = nums(rest); tex.push([v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0)]); }
            "o" | "g" if (w == "o") == by_object => { if !cur.tris.is_empty() { pack.pieces.push(std::mem::take(&mut cur)); map.clear(); } cur.name = rest.trim().to_string(); }
            "usemtl" => mat = Some(pack.mat(rest.trim())),
            "mtllib" => if let Some(m) = find_file(files, rest).or_else(|| files.iter().find(|f| ext(&f.0) == "mtl").map(|f| &f.1[..])) { mtl(&String::from_utf8_lossy(m), files, &mut pack); }
            "f" => {
                let (mut ids, mut uv) = (vec![], vec![]);
                for c in rest.split_whitespace() {
                    let mut k = c.split('/'); let fix = |s: Option<&str>, n: usize| s.and_then(|s| s.parse::<i64>().ok()).map(|i| if i < 0 { n as i64 + i } else { i - 1 }).filter(|i| *i >= 0 && (*i as usize) < n).map(|i| i as usize);
                    let Some(v) = fix(k.next(), pos.len()) else { return Err("وجه يشير لرأس غير موجود".into()) };
                    ids.push(*map.entry(v as u32).or_insert_with(|| { cur.pos.push(pos[v]); if !col.is_empty() { cur.color.push(col.get(v).copied().unwrap_or([1.0; 3])); } cur.pos.len() as u32 - 1 }));
                    if let Some(t) = fix(k.next(), tex.len()) { uv.push(tex[t]); }
                }
                cur.face(&ids, &uv, mat);
            }
            _ => {}
        }
    }
    pack.pieces.push(cur);
    for p in &mut pack.pieces { if p.color.len() != p.pos.len() { p.color.clear(); } }
    Ok(pack)
}
fn mtl(text: &str, files: &Files, pack: &mut Pack) {
    let mut at = None;
    for line in text.lines() {
        let line = line.trim(); let (w, rest) = line.split_once(char::is_whitespace).unwrap_or((line, "")); let rest = rest.trim(); let v = nums(rest);
        if w == "newmtl" { at = Some(pack.mat(rest) as usize); continue; }
        let Some(i) = at else { continue };
        match w {
            "Kd" => if let Some(c) = v3(&v) { pack.mats[i].color = c; }
            "Ke" => if let Some(c) = v3(&v) { pack.mats[i].glow = c; }
            "d" => if let Some(a) = v.first() { pack.mats[i].alpha = *a; }
            "Tr" => if let Some(a) = v.first() { pack.mats[i].alpha = 1.0 - a; }
            "Ns" => if let Some(a) = v.first() { pack.mats[i].rough = (1.0 - (a / 1000.0).clamp(0.0, 1.0).sqrt()).max(0.05); }
            "Pr" => if let Some(a) = v.first() { pack.mats[i].rough = *a; }
            "Pm" => if let Some(a) = v.first() { pack.mats[i].metal = *a; }
            "map_Kd" => { let im = pack.image(files, rest).or_else(|| pack.image(files, rest.rsplit(char::is_whitespace).next().unwrap_or(""))); if im.is_some() { pack.mats[i].image = im; if pack.mats[i].color == [0.0; 3] { pack.mats[i].color = [1.0; 3]; } } }
            _ => {}
        }
    }
}

// ───── PLY ─────
fn ply(d: &[u8], files: &Files) -> R<Pack> {
    let bad = || "ملف PLY تالف".to_string();
    let end = d.windows(10).position(|w| w == b"end_header").ok_or_else(bad)?;
    let body = end + 10 + d[end + 10..].iter().position(|&b| b == b'\n').ok_or_else(bad)? + 1;
    let head = String::from_utf8_lossy(&d[..end]); let mut pack = Pack::default();
    struct El { name: String, n: usize, props: Vec<(String, String, Option<String>)> }
    let (mut els, mut fmt): (Vec<El>, String) = (vec![], "ascii".into());
    for l in head.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.as_slice() {
            ["format", f, ..] => fmt = f.to_string(),
            ["element", n, c] => els.push(El { name: n.to_string(), n: c.parse().map_err(|_| bad())?, props: vec![] }),
            ["property", "list", c, t, n] => els.last_mut().ok_or_else(bad)?.props.push((n.to_string(), t.to_string(), Some(c.to_string()))),
            ["property", t, n] => els.last_mut().ok_or_else(bad)?.props.push((n.to_string(), t.to_string(), None)),
            ["comment", "TextureFile", f @ ..] => if let Some(i) = pack.image(files, &f.join(" ")) { let mut m = Mat::new("t", [1.0; 3]); m.image = Some(i); pack.mats.push(m); }
            _ => {}
        }
    }
    let ascii = fmt == "ascii"; let big = fmt == "binary_big_endian"; let mut at = body;
    let mut take = |t: &str| -> Option<f64> {
        if ascii { while d.get(at)?.is_ascii_whitespace() { at += 1; } let s = at; while d.get(at).is_some_and(|b| !b.is_ascii_whitespace()) { at += 1; } return std::str::from_utf8(&d[s..at]).ok()?.parse().ok(); }
        let n = match t { "char" | "uchar" | "int8" | "uint8" => 1, "short" | "ushort" | "int16" | "uint16" => 2, "int" | "uint" | "int32" | "uint32" | "float" | "float32" => 4, "double" | "float64" => 8, _ => return None };
        let mut b = [0u8; 8]; b[..n].copy_from_slice(d.get(at..at + n)?); at += n; if big { b[..n].reverse(); }
        Some(match t { "char" | "int8" => b[0] as i8 as f64, "uchar" | "uint8" => b[0] as f64, "short" | "int16" => i16::from_le_bytes([b[0], b[1]]) as f64, "ushort" | "uint16" => u16::from_le_bytes([b[0], b[1]]) as f64, "int" | "int32" => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, "uint" | "uint32" => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64, "double" | "float64" => f64::from_le_bytes(b), _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64 })
    };
    let mut p = Piece::named("مستورد"); let mut uvs: Vec<[f32; 2]> = vec![]; let skin = (!pack.mats.is_empty()).then_some(0);
    for e in &els {
        let col = |n: &[&str]| e.props.iter().position(|q| n.contains(&q.0.as_str()));
        if e.props.is_empty() { continue; }
        let (x, y, z) = (col(&["x"]), col(&["y"]), col(&["z"])); let rgb = [col(&["red", "r", "diffuse_red"]), col(&["green", "g", "diffuse_green"]), col(&["blue", "b", "diffuse_blue"])]; let st = [col(&["s", "u", "texture_u"]), col(&["t", "v", "texture_v"])];
        for _ in 0..e.n {
            let (mut row, mut lists) = (Vec::with_capacity(e.props.len()), vec![]);
            for (name, t, c) in &e.props { match c { Some(c) => { let n = take(c).ok_or_else(bad)? as usize; if n > 1_000_000 { return Err(bad()); } let mut l = Vec::with_capacity(n); for _ in 0..n { l.push(take(t).ok_or_else(bad)?); } lists.push((name, l)); row.push(0.0); } None => row.push(take(t).ok_or_else(bad)?) } }
            if e.name == "vertex" {
                let (Some(x), Some(y), Some(z)) = (x, y, z) else { return Err(bad()) }; p.pos.push([row[x] as f32, row[y] as f32, row[z] as f32]);
                if let [Some(r), Some(g), Some(b)] = rgb { let k = if e.props[r].1.contains("char") || e.props[r].1.contains("int8") { 1.0 / 255.0 } else if e.props[r].1.contains("short") { 1.0 / 65535.0 } else { 1.0 }; p.color.push([r, g, b].map(|i| (row[i] * k) as f32)); }
                if let [Some(s), Some(t)] = st { uvs.push([row[s] as f32, row[t] as f32]); }
            } else if e.name == "face" {
                let ids: Vec<u32> = lists.iter().find(|l| l.0.starts_with("vert")).map_or(vec![], |l| l.1.iter().map(|&v| v as u32).collect());
                let uv: Vec<[f32; 2]> = lists.iter().find(|l| l.0 == "texcoord").map(|l| l.1.chunks_exact(2).map(|c| [c[0] as f32, c[1] as f32]).collect()).unwrap_or_else(|| ids.iter().filter_map(|&i| uvs.get(i as usize).copied()).collect());
                p.face(&ids, &uv, skin);
            } else if e.name == "tristrips" {
                let l: Vec<i64> = lists.first().map_or(vec![], |l| l.1.iter().map(|&v| v as i64).collect());
                for s in l.split(|&v| v < 0) { for (k, t) in s.windows(3).enumerate() { let t = [t[0] as u32, t[1] as u32, t[2] as u32]; p.face(&if k % 2 == 0 { t } else { [t[1], t[0], t[2]] }, &[], skin); } }
            }
        }
    }
    if p.tris.is_empty() && !p.pos.is_empty() { return Err("هذا مسح نقاط بس (بدون أوجه)، وبُعد يحتاج سطح".into()); }
    pack.pieces.push(p);
    Ok(pack)
}

// ───── OFF ─────
fn off(text: &str) -> R<Pack> {
    let bad = || "ملف OFF تالف".to_string();
    let mut lines = text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty());
    let first = lines.next().ok_or_else(bad)?; let tail = first.trim_start_matches(|c: char| c.is_ascii_alphabetic()); let normals = first.split("OFF").next().unwrap_or("").contains('N');
    let counts = nums(if tail.trim().is_empty() { lines.next().ok_or_else(bad)? } else { tail }); let (nv, nf) = (*counts.first().ok_or_else(bad)? as usize, *counts.get(1).ok_or_else(bad)? as usize);
    let mut pack = Pack::default(); let mut p = Piece::named("مستورد");
    let tint = |c: &[f32]| { let c = [c[0], c[1], c[2]]; if c.iter().any(|v| *v > 1.0) { mul(c, 1.0 / 255.0) } else { c } };
    for _ in 0..nv { let v = nums(lines.next().ok_or_else(bad)?); p.pos.push(v3(&v).ok_or_else(bad)?); let c = &v[(if normals { 6 } else { 3 }).min(v.len())..]; if c.len() >= 3 { p.color.push(tint(c)); } }
    for _ in 0..nf {
        let v = nums(lines.next().ok_or_else(bad)?); let n = *v.first().ok_or_else(bad)? as usize; let ids: Vec<u32> = v.get(1..1 + n).ok_or_else(bad)?.iter().map(|&x| x as u32).collect(); let c = &v[1 + n..];
        let m = (c.len() >= 3).then(|| { let c = tint(c); let k = format!("{c:?}"); let i = pack.mat(&k); pack.mats[i as usize].color = c; i }); p.face(&ids, &[], m);
    }
    if p.color.len() != p.pos.len() { p.color.clear(); }
    pack.pieces.push(p); Ok(pack)
}

// ───── 3MF و AMF ─────
fn hex_color(s: &str) -> Option<V3> { let s = s.trim().trim_start_matches('#'); let v = u32::from_str_radix(s.get(..6)?, 16).ok()?; Some([(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32].map(|c| c / 255.0)) }
fn threemf(files: &Files) -> R<Pack> {
    let mut pack = Pack::default(); let mut roots = vec![];
    for f in files.iter().filter(|f| ext(&f.0) == "model") { roots.push((f.0.trim_start_matches('/').to_string(), xml(&String::from_utf8_lossy(&f.1))?)); }
    let mut objects: HashMap<(usize, String), &Xml> = HashMap::new(); let mut tints: HashMap<(usize, String), Vec<u32>> = HashMap::new(); let mut build_at = None;
    for (r, (_, x)) in roots.iter().enumerate() {
        let Some(model) = x.find("model") else { continue };
        for res in model.all("resources") { for k in &res.kids { match k.name.as_str() {
            "object" => { objects.insert((r, k.get("id").into()), k); }
            "basematerials" | "colorgroup" => { let list = k.kids.iter().filter_map(|b| { let c = hex_color(if b.get("displaycolor").is_empty() { b.get("color") } else { b.get("displaycolor") })?; let key = format!("{c:?}"); let i = pack.mat(&key); pack.mats[i as usize].color = c; Some(i) }).collect(); tints.insert((r, k.get("id").into()), list); }
            _ => {}
        } } }
        if model.kid("build").is_some_and(|b| !b.kids.is_empty()) && build_at.is_none() { build_at = Some(r); }
    }
    let tf = |s: &str| { let v = nums(s); if v.len() >= 12 { [[v[0], v[3], v[6], v[9]], [v[1], v[4], v[7], v[10]], [v[2], v[5], v[8], v[11]]] } else { ONE } };
    struct Cx<'a> { objects: &'a HashMap<(usize, String), &'a Xml>, tints: &'a HashMap<(usize, String), Vec<u32>>, roots: &'a [(String, Xml)] }
    fn walk(cx: &Cx, r: usize, id: &str, m: M, depth: usize, tf: &dyn Fn(&str) -> M, out: &mut Vec<Piece>) {
        let Some(o) = cx.objects.get(&(r, id.to_string())).filter(|_| depth < 16 && out.len() < 2000) else { return };
        let tint = |pid: &str, i: &str| cx.tints.get(&(r, pid.to_string())).and_then(|l| l.get(i.parse::<usize>().ok()?)).copied();
        if let Some(mesh) = o.kid("mesh") {
            let mut p = Piece::named(if o.get("name").is_empty() { "مستورد" } else { o.get("name") });
            let f = |x: &Xml, k: &str| x.get(k).parse::<f32>().unwrap_or(f32::NAN); let whole = tint(o.get("pid"), o.get("pindex"));
            for v in mesh.all("vertices").flat_map(|v| v.all("vertex")) { p.pos.push([f(v, "x"), f(v, "y"), f(v, "z")]); }
            for t in mesh.all("triangles").flat_map(|v| v.all("triangle")) { let i = |k: &str| t.get(k).parse().unwrap_or(u32::MAX); let c = if t.get("p1").is_empty() { whole } else { tint(if t.get("pid").is_empty() { o.get("pid") } else { t.get("pid") }, t.get("p1")) }; p.face(&[i("v1"), i("v2"), i("v3")], &[], c.or(whole)); }
            p.place(&mm(&Z_UP, &m)); out.push(p);
        }
        for c in o.all("components").flat_map(|c| c.all("component")) { let r = if c.get("path").is_empty() { r } else { cx.roots.iter().position(|x| x.0 == c.get("path").trim_start_matches('/')).unwrap_or(r) }; walk(cx, r, c.get("objectid"), mm(&m, &tf(c.get("transform"))), depth + 1, tf, out); }
    }
    let cx = Cx { objects: &objects, tints: &tints, roots: &roots }; let mut out = vec![];
    if let Some(r) = build_at { for i in roots[r].1.find("build").into_iter().flat_map(|b| b.all("item")) { let at = if i.get("path").is_empty() { r } else { roots.iter().position(|x| x.0 == i.get("path").trim_start_matches('/')).unwrap_or(r) }; walk(&cx, at, i.get("objectid"), tf(i.get("transform")), 0, &tf, &mut out); } }
    else { for (r, id) in objects.keys() { walk(&cx, *r, id, ONE, 0, &tf, &mut out); } }
    drop(objects); pack.pieces = out; Ok(pack)
}
fn amf(text: &str) -> R<Pack> {
    let x = xml(text)?; let mut pack = Pack::default(); let mut objs = vec![]; x.every("object", &mut objs);
    let num = |x: &Xml, k: &str| x.kid(k).and_then(|k| k.text.trim().parse::<f32>().ok());
    let color = |x: &Xml| x.kid("color").and_then(|c| Some([num(c, "r")?, num(c, "g")?, num(c, "b")?]));
    let mut mats = vec![]; x.every("material", &mut mats); for m in mats { let i = pack.mat(m.get("id")) as usize; if let Some(c) = color(m) { pack.mats[i].color = c; } }
    for o in objs { let whole = color(o); for mesh in o.all("mesh") {
        let mut p = Piece::named("مستورد");
        for v in mesh.all("vertices").flat_map(|v| v.all("vertex")) { let c = v.kid("coordinates").ok_or("ملف AMF تالف")?; p.pos.push([num(c, "x"), num(c, "y"), num(c, "z")].map(|v| v.unwrap_or(f32::NAN))); }
        for vol in mesh.all("volume") { let m = color(vol).or(whole).map(|c| { let i = pack.mat(&format!("{c:?}")); pack.mats[i as usize].color = c; i }).or_else(|| (!vol.get("materialid").is_empty()).then(|| pack.mat(vol.get("materialid")))); for t in vol.all("triangle") { p.face(&["v1", "v2", "v3"].map(|k| num(t, k).map_or(u32::MAX, |v| v as u32)), &[], m); } }
        p.place(&Z_UP); pack.pieces.push(p);
    } }
    Ok(pack)
}

// ───── Collada ─────
fn dae(text: &str, files: &Files) -> R<Pack> {
    let x = xml(text)?; let root = x.find("COLLADA").ok_or("ملف DAE تالف")?; let mut pack = Pack::default();
    let mut ids: HashMap<&str, &Xml> = HashMap::new();
    fn index<'a>(x: &'a Xml, m: &mut HashMap<&'a str, &'a Xml>) { let i = x.get("id"); if !i.is_empty() { m.entry(i).or_insert(x); } for k in &x.kids { index(k, m); } }
    index(root, &mut ids);
    let by = |s: &str| ids.get(s.trim().trim_start_matches('#')).copied();
    let floats = |src: &Xml| -> (Vec<f32>, usize) { let v = src.kid("float_array").map_or(vec![], |f| nums(&f.text)); let s = src.find("accessor").and_then(|a| a.get("stride").parse().ok()).unwrap_or(1usize).max(1); (v, s) };
    // الخامات
    for m in root.all("library_materials").flat_map(|l| l.all("material")) {
        let i = pack.mat(m.get("id")) as usize;
        let Some(fx) = m.kid("instance_effect").and_then(|e| by(e.get("url"))) else { continue };
        let mut params = vec![]; fx.every("newparam", &mut params);
        if let Some(d) = fx.find("diffuse") {
            if let Some(c) = d.kid("color").and_then(|c| v3(&nums(&c.text))) { pack.mats[i].color = c; }
            if let Some(t) = d.kid("texture") {
                let mut name = t.get("texture").to_string();
                for _ in 0..3 { if let Some(p) = params.iter().find(|p| p.get("sid") == name) { if let Some(s) = p.find("source").or(p.find("init_from")) { name = s.text.trim().to_string(); } else if let Some(s) = p.find("instance_image") { name = s.get("url").to_string(); } } }
                let file = by(&name).and_then(|im| im.find("init_from")).map(|f| f.find("ref").map_or(f.text.clone(), |r| r.text.clone())).unwrap_or(name);
                if let Some(im) = pack.image(files, &file) { pack.mats[i].image = Some(im); pack.mats[i].color = [1.0; 3]; }
            }
        }
        if let Some(c) = fx.find("emission").and_then(|d| d.kid("color")).and_then(|c| v3(&nums(&c.text))) { pack.mats[i].glow = c; }
    }
    // مجسم واحد: قائمة رؤوسه بترتيب الملف حتى الأوزان تنطبق
    let geometry = |g: &Xml, binds: &HashMap<String, u32>| -> Option<Piece> {
        let mesh = g.kid("mesh")?; let mut p = Piece::named(if g.get("name").is_empty() { "مستورد" } else { g.get("name") }); let mut tint: Vec<V3> = vec![];
        for prim in mesh.kids.iter().filter(|k| ["triangles", "polylist", "polygons", "tristrips", "trifans"].contains(&k.name.as_str())) {
            let (mut at, mut uv, mut col, mut step) = (None, None, None, 0);
            for i in prim.all("input") {
                let o: usize = i.get("offset").parse().unwrap_or(0); step = step.max(o + 1); let src = by(i.get("source"))?;
                match i.get("semantic") {
                    "VERTEX" => { for v in src.all("input") { let s = by(v.get("source"))?; if v.get("semantic") == "POSITION" { at = Some(o); if p.pos.is_empty() { let (f, k) = floats(s); p.pos = f.chunks_exact(k.max(3)).map(|c| [c[0], c[1], c[2]]).collect(); } } else if v.get("semantic") == "COLOR" { col = Some((o, floats(s))); } } }
                    "TEXCOORD" if uv.is_none() => uv = Some((o, floats(src))), "COLOR" => col = Some((o, floats(src))), _ => {}
                }
            }
            let at = at?; let mat = binds.get(prim.get("material")).copied();
            if col.is_some() { tint.resize(p.pos.len(), [1.0; 3]); }
            let mut emit = |c: &[u32]| {
                let n = c.len() / step; let v: Vec<u32> = (0..n).map(|k| c[k * step + at]).collect();
                let t: Vec<[f32; 2]> = uv.as_ref().map_or(vec![], |(o, (f, s))| (0..n).filter_map(|k| { let i = c[k * step + o] as usize * s; Some([*f.get(i)?, *f.get(i + 1)?]) }).collect());
                if let Some((o, (f, s))) = &col { for k in 0..n { let i = c[k * step + o] as usize * s; if let (Some(q), Some(slot)) = (f.get(i..i + 3), tint.get_mut(v[k] as usize)) { *slot = [q[0], q[1], q[2]]; } } }
                p.face(&v, &t, mat);
            };
            let ints = |s: &str| s.split_whitespace().filter_map(|v| v.parse::<u32>().ok()).collect::<Vec<u32>>();
            match prim.name.as_str() {
                "triangles" => for q in prim.all("p") { for c in ints(&q.text).chunks_exact(step * 3) { emit(c); } }
                "polygons" => for q in prim.all("p") { emit(&ints(&q.text)); }
                "polylist" => { let l = prim.kid("p").map_or(vec![], |q| ints(&q.text)); let mut s = 0; for n in prim.kid("vcount").map_or(vec![], |q| ints(&q.text)) { let e = s + n as usize * step; if let Some(c) = l.get(s..e) { emit(c); } s = e; } }
                kind => for q in prim.all("p") { let l = ints(&q.text); let n = l.len() / step; for k in 2..n { let g = |i: usize| &l[i * step..(i + 1) * step]; let t = if kind == "trifans" { [0, k - 1, k] } else if k % 2 == 0 { [k - 2, k - 1, k] } else { [k - 1, k - 2, k] }; emit(&[g(t[0]), g(t[1]), g(t[2])].concat()); } }
            }
        }
        if tint.len() == p.pos.len() { p.color = tint; }
        Some(p)
    };
    let up = match root.find("up_axis").map(|u| u.text.trim().to_string()).as_deref() { Some("Z_UP") => Z_UP, Some("X_UP") => [[0.0, -1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]], _ => ONE };
    let local = |n: &Xml| { let mut m = ONE; for k in &n.kids { let v = nums(&k.text); m = match (k.name.as_str(), v.len()) {
        ("matrix", 16..) => mm(&m, &[[v[0], v[1], v[2], v[3]], [v[4], v[5], v[6], v[7]], [v[8], v[9], v[10], v[11]]]), ("translate", 3..) => mm(&m, &shift([v[0], v[1], v[2]])), ("rotate", 4..) => mm(&m, &spin([v[0], v[1], v[2]], v[3].to_radians())), ("scale", 3..) => mm(&m, &scale([v[0], v[1], v[2]])), _ => m }; } m };
    let scene = root.kid("scene").and_then(|s| s.kid("instance_visual_scene")).and_then(|s| by(s.get("url"))).or_else(|| root.find("visual_scene"));
    let mut names: Vec<(String, String)> = vec![]; // (sid، الاسم) للعظام
    let mut todo: Vec<(&Xml, M, Option<usize>, usize)> = scene.into_iter().flat_map(|s| s.all("node")).map(|n| (n, up, None, 0)).collect(); todo.reverse();
    let mut uses = vec![];
    while let Some((n, m, bone, d)) = todo.pop() {
        if d > 200 || uses.len() > 5000 { continue; }
        let m = mm(&m, &local(n)); let mut here = bone;
        if n.get("type") == "JOINT" && pack.bones.len() < 1024 { here = Some(pack.bones.len()); let name = [n.get("name"), n.get("sid"), n.get("id")].into_iter().find(|s| !s.is_empty()).unwrap_or("عظم").to_string(); names.push((n.get("sid").to_string(), name.clone())); pack.bones.push((name, [m[0][3], m[1][3], m[2][3]], bone)); }
        for k in n.kids.iter().rev() { if k.name == "node" { todo.push((k, m, here, d + 1)); } else if k.name == "instance_node" { if let Some(t) = by(k.get("url")) { todo.push((t, m, here, d + 1)); } } }
        for k in n.kids.iter().filter(|k| k.name == "instance_geometry" || k.name == "instance_controller") { uses.push((k, m)); }
    }
    for (u, m) in uses {
        let mut list = vec![]; u.every("instance_material", &mut list);
        let binds: HashMap<String, u32> = list.iter().map(|b| (b.get("symbol").to_string(), pack.mat(b.get("target").trim_start_matches('#')))).collect();
        let Some(mut t) = by(u.get("url")) else { continue }; let skin = if t.name == "controller" { t.kid("skin") } else { None };
        if let Some(s) = skin { let Some(g) = by(s.get("source")) else { continue }; t = g; }
        let Some(mut p) = geometry(t, &binds) else { continue };
        if let Some(s) = skin {
            if let Some(b) = s.kid("bind_shape_matrix").map(|b| nums(&b.text)).filter(|v| v.len() >= 16) { p.place(&[[b[0], b[1], b[2], b[3]], [b[4], b[5], b[6], b[7]], [b[8], b[9], b[10], b[11]]]); }
            if let Some(w) = s.kid("vertex_weights") {
                let input = |k: &str| w.all("input").find(|i| i.get("semantic") == k); let off = |k: &str| input(k).and_then(|i| i.get("offset").parse::<usize>().ok());
                if let (Some(jo), Some(wo), Some(js), Some(ws)) = (off("JOINT"), off("WEIGHT"), input("JOINT").and_then(|i| by(i.get("source"))), input("WEIGHT").and_then(|i| by(i.get("source")))) {
                    let joints: Vec<String> = js.kids.iter().find(|k| k.name.ends_with("_array")).map_or(vec![], |a| a.text.split_whitespace().map(|s| names.iter().find(|n| n.0 == s || n.1 == s).map_or(s.to_string(), |n| n.1.clone())).collect());
                    let (ws, _) = floats(ws); let step = w.all("input").count(); let v: Vec<i64> = w.kid("v").map_or(vec![], |v| v.text.split_whitespace().filter_map(|x| x.parse().ok()).collect());
                    p.groups = joints.iter().map(|j| (j.clone(), vec![0.0; p.pos.len()])).collect(); let mut at = 0;
                    for (i, c) in w.kid("vcount").map_or(vec![], |v| nums(&v.text)).iter().enumerate() { for _ in 0..(*c as usize).min(4096) { if let (Some(&j), Some(&k)) = (v.get(at + jo), v.get(at + wo)) { if let (Some(g), Some(&w)) = (p.groups.get_mut(j.max(0) as usize), ws.get(k.max(0) as usize)) { if let Some(x) = g.1.get_mut(i) { *x = w; } } } at += step; } }
                    p.groups.retain(|g| g.1.iter().any(|w| *w > 0.0));
                }
            }
            p.place(&up);
        } else { p.place(&m); }
        pack.pieces.push(p);
    }
    if pack.pieces.is_empty() { for g in root.all("library_geometries").flat_map(|l| l.all("geometry")) { if let Some(mut p) = geometry(g, &HashMap::new()) { p.place(&up); pack.pieces.push(p); } } }
    Ok(pack)
}

// ───── X3D و VRML ─────
/// VRML97 يتحول لنفس شجرة X3D
fn vrml(text: &str) -> R<Xml> {
    let mut t: Vec<String> = vec![]; let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '#' { for d in it.by_ref() { if d == '\n' { break; } } } else if c == '"' { let mut s = String::from("\""); while let Some(d) = it.next() { if d == '\\' { s.extend(it.next()); } else if d == '"' { break; } else { s.push(d); } } t.push(s); }
        else if "{}[]".contains(c) { t.push(c.to_string()); } else if !c.is_whitespace() && c != ',' { let mut s = String::from(c); while let Some(&d) = it.peek() { if d.is_whitespace() || "{}[],#\"".contains(d) { break; } s.push(d); it.next(); } t.push(s); }
    }
    let word = |s: &str| s.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && !["TRUE", "FALSE", "NULL", "IS"].contains(&s);
    fn node(t: &[String], i: &mut usize, d: usize, word: &dyn Fn(&str) -> bool) -> Option<Xml> {
        if d > 200 { return None; }
        let (mut def, mut it_is) = (String::new(), String::new());
        if t.get(*i)? == "USE" { it_is = t.get(*i + 1)?.clone(); *i += 2; let mut x = Xml::new("USE"); x.attrs.push(("USE".into(), it_is)); return Some(x); }
        if t.get(*i)? == "DEF" { def = t.get(*i + 1)?.clone(); *i += 2; }
        it_is.push_str(t.get(*i)?); let mut x = Xml::new(&it_is); *i += 1; if t.get(*i)? != "{" { return Some(x); } *i += 1;
        if !def.is_empty() { x.attrs.push(("DEF".into(), def)); }
        while *i < t.len() && t[*i] != "}" {
            let f = t[*i].clone(); *i += 1;
            if !word(&f) { continue; }
            match t.get(*i).map(|s| s.as_str()) {
                Some("[") => { *i += 1; let mut v = String::new(); while *i < t.len() && t[*i] != "]" { if word(&t[*i]) { if let Some(k) = node(t, i, d + 1, word) { x.kids.push(k); } } else { v.push_str(t[*i].trim_start_matches('"')); v.push(' '); *i += 1; } } *i += 1; x.attrs.push((f, v)); }
                Some(s) if word(s) => { let k = node(t, i, d + 1, word)?; x.kids.push(k); }
                _ => { let mut v = String::new(); while *i < t.len() && !word(&t[*i]) && t[*i] != "}" { v.push_str(t[*i].trim_start_matches('"')); v.push(' '); *i += 1; } x.attrs.push((f, v)); }
            }
        }
        *i += 1; Some(x)
    }
    let mut root = Xml::new("Scene"); let mut i = 0;
    while i < t.len() { let s = i; if word(&t[i]) { if t[i] == "PROTO" || t[i] == "ROUTE" { i += 1; continue; } if let Some(n) = node(&t, &mut i, 0, &word) { root.kids.push(n); } } if i == s { i += 1; } }
    Ok(root)
}
fn x3d(root: &Xml, files: &Files) -> R<Pack> {
    let mut defs: HashMap<&str, &Xml> = HashMap::new();
    fn index<'a>(x: &'a Xml, m: &mut HashMap<&'a str, &'a Xml>) { let i = x.get("DEF"); if !i.is_empty() { m.entry(i).or_insert(x); } for k in &x.kids { index(k, m); } }
    index(root, &mut defs);
    fn real<'a>(x: &'a Xml, defs: &HashMap<&'a str, &'a Xml>) -> &'a Xml { defs.get(x.get("USE")).copied().unwrap_or(x) }
    fn kid<'a>(p: &'a Xml, n: &str, defs: &HashMap<&'a str, &'a Xml>) -> Option<&'a Xml> { p.kids.iter().map(|k| real(k, defs)).find(|k| k.name == n) }
    let mut pack = Pack::default(); let mut pics: HashMap<String, Option<usize>> = HashMap::new();
    let mut todo = vec![(root, ONE, 0)];
    while let Some((x, m, d)) = todo.pop() {
        if d > 200 || pack.pieces.len() > 5000 { continue; }
        let x = real(x, &defs); let mut m = m;
        if x.name == "Transform" {
            let g = |k: &str, n: usize| Some(nums(x.get(k))).filter(|v| v.len() >= n); let c = g("center", 3).map_or([0.0; 3], |v| [v[0], v[1], v[2]]);
            if let Some(v) = g("translation", 3) { m = mm(&m, &shift([v[0], v[1], v[2]])); } m = mm(&m, &shift(c)); if let Some(v) = g("rotation", 4) { m = mm(&m, &spin([v[0], v[1], v[2]], v[3])); }
            if let Some(v) = g("scale", 3) { let so = g("scaleOrientation", 4).unwrap_or(vec![0.0; 4]); let a = [so[0], so[1], so[2]]; m = mm(&mm(&mm(&m, &spin(a, so[3])), &scale([v[0], v[1], v[2]])), &spin(a, -so[3])); } m = mm(&m, &shift(mul(c, -1.0)));
        }
        if x.name != "Shape" { for k in x.kids.iter().rev() { todo.push((k, m, d + 1)); } continue; }
        let look = kid(x, "Appearance", &defs); let mi = pack.mats.len() as u32; let mut mat = Mat::new(&format!("m{mi}"), [0.8; 3]);
        if let Some(a) = look.and_then(|a| kid(a, "Material", &defs)) { if let Some(c) = v3(&nums(a.get("diffuseColor"))) { mat.color = c; } if let Some(c) = v3(&nums(a.get("emissiveColor"))) { mat.glow = c; } if let Some(t) = nums(a.get("transparency")).first() { mat.alpha = 1.0 - t; } if let Some(s) = nums(a.get("shininess")).first() { mat.rough = 1.0 - s.clamp(0.0, 0.9); } }
        if let Some(t) = look.and_then(|a| kid(a, "ImageTexture", &defs)) { let u = t.get("url").replace('"', " "); let u = u.trim().to_string(); mat.image = *pics.entry(u.clone()).or_insert_with(|| pack.image(files, &u).or_else(|| u.split_whitespace().find_map(|u| pack.image(files, u)))); if mat.image.is_some() { mat.color = [1.0; 3]; } }
        let mut p = Piece::named([x.get("DEF"), "مستورد"].into_iter().find(|s| !s.is_empty()).unwrap());
        for g in &x.kids {
            let g = real(g, &defs); let one = |k: &str, d: f32| nums(g.get(k)).first().copied().unwrap_or(d);
            match g.name.as_str() {
                "IndexedFaceSet" | "IndexedTriangleSet" | "TriangleSet" | "IndexedTriangleStripSet" | "IndexedTriangleFanSet" => {
                    p.pos = kid(g, "Coordinate", &defs).map_or(vec![], |c| threes(&nums(c.get("point")))); let uv: Vec<[f32; 2]> = kid(g, "TextureCoordinate", &defs).map_or(vec![], |c| nums(c.get("point")).chunks_exact(2).map(|c| [c[0], c[1]]).collect());
                    let col = kid(g, "Color", &defs).map_or(vec![], |c| threes(&nums(c.get("color")))); let ints = |k: &str| nums(g.get(k)).iter().map(|v| *v as i64).collect::<Vec<i64>>(); let flip = g.get("ccw").to_lowercase().contains("false");
                    if !col.is_empty() && col.len() == p.pos.len() { p.color = col; }
                    let faces: Vec<Vec<i64>> = match g.name.as_str() { "IndexedFaceSet" => ints("coordIndex").split(|v| *v < 0).map(|f| f.to_vec()).collect(), "IndexedTriangleSet" => ints("index").chunks_exact(3).map(|c| c.to_vec()).collect(), "TriangleSet" => (0..p.pos.len() as i64 / 3).map(|k| vec![k * 3, k * 3 + 1, k * 3 + 2]).collect(),
                        n => ints("index").split(|v| *v < 0).flat_map(|s| (2..s.len()).map(|k| if n.contains("Fan") { vec![s[0], s[k - 1], s[k]] } else if k % 2 == 0 { vec![s[k - 2], s[k - 1], s[k]] } else { vec![s[k - 1], s[k - 2], s[k]] }).collect::<Vec<_>>()).collect() };
                    let ti: Vec<Vec<i64>> = ints("texCoordIndex").split(|v| *v < 0).map(|f| f.to_vec()).collect();
                    for (k, f) in faces.iter().enumerate() { let t = ti.get(k).filter(|t| t.len() == f.len()).unwrap_or(f); let mut c: Vec<[f32; 2]> = t.iter().filter_map(|&i| uv.get(i as usize).copied()).collect(); let mut v: Vec<u32> = f.iter().map(|&i| i as u32).collect(); if flip { v.reverse(); c.reverse(); } p.face(&v, &c, Some(mi)); }
                }
                "Box" => { let s = v3(&nums(g.get("size"))).unwrap_or([2.0; 3]); let mut b = crate::gen::Build::default(); b.cuboid(mul(s, -0.5), mul(s, 0.5), [1.0; 3]); take(&mut p, b.mesh(), mi); }
                "Sphere" => { let mut b = crate::gen::Build::default(); b.blob([0.0; 3], [one("radius", 1.0); 3], 24, [1.0; 3]); take(&mut p, b.mesh(), mi); }
                "Cylinder" => take(&mut p, crate::gen::cylinder(one("radius", 1.0), one("height", 2.0), 32), mi), "Cone" => take(&mut p, crate::gen::cone(one("bottomRadius", 1.0), one("height", 2.0), 32), mi), _ => {}
            }
        }
        if !p.tris.is_empty() { p.place(&m); pack.pieces.push(p); pack.mats.push(mat); }
    }
    Ok(pack)
}
fn take(p: &mut Piece, m: Mesh, mat: u32) { p.pos = m.pos; for t in m.tris { p.face(&t, &[], Some(mat)); } }

// ───── MagicaVoxel ─────
fn vox(d: &[u8]) -> R<Pack> {
    let bad = || "ملف VOX تالف".to_string(); let i32a = |b: &[u8], i: usize| b.get(i..i + 4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let (mut at, mut size, mut models, mut pal) = (20, [0i32; 3], vec![], None::<Vec<V3>>); let mut nodes: HashMap<i32, (char, Vec<i32>, [i32; 3], u8)> = HashMap::new();
    while let Some(id) = d.get(at..at + 4) {
        let (n, k) = (i32a(d, at + 4).ok_or_else(bad)? as usize, i32a(d, at + 8).ok_or_else(bad)?); let b = d.get(at + 12..(at + 12).checked_add(n).ok_or_else(bad)?).ok_or_else(bad)?; let _ = k; at += 12 + n;
        match id {
            b"SIZE" => size = [0, 4, 8].map(|i| i32a(b, i).unwrap_or(0)), b"XYZI" => models.push((size, b.get(4..).ok_or_else(bad)?.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect::<Vec<[u8; 4]>>())),
            b"RGBA" => pal = Some(b.chunks_exact(4).map(|c| [c[0], c[1], c[2]].map(|v| v as f32 / 255.0)).collect()),
            b"nTRN" | b"nGRP" | b"nSHP" => { let parse = || -> Option<()> {
                let mut i = 0; let mut int = |i: &mut usize| { let v = i32a(b, *i); *i += 4; v };
                let dict = |i: &mut usize, int: &mut dyn FnMut(&mut usize) -> Option<i32>| -> Option<Vec<(String, String)>> { let n = int(i)?; let mut o = vec![]; for _ in 0..n.clamp(0, 64) { let mut s = || -> Option<String> { let l = int(i)? as usize; let t = String::from_utf8_lossy(b.get(*i..*i + l)?).into_owned(); *i += l; Some(t) }; o.push((s()?, s()?)); } Some(o) };
                let id_ = int(&mut i)?; dict(&mut i, &mut int)?; let (mut kids, mut t, mut r) = (vec![], [0; 3], 4u8);
                if id == b"nTRN" { kids.push(int(&mut i)?); int(&mut i)?; int(&mut i)?; if int(&mut i)? > 0 { for (k, v) in dict(&mut i, &mut int)? { if k == "_t" { let v: Vec<i32> = v.split_whitespace().filter_map(|x| x.parse().ok()).collect(); if v.len() == 3 { t = [v[0], v[1], v[2]]; } } else if k == "_r" { r = v.parse().unwrap_or(4); } } } }
                else { for _ in 0..int(&mut i)?.clamp(0, 100_000) { kids.push(int(&mut i)?); if id == b"nSHP" { dict(&mut i, &mut int)?; } } }
                nodes.insert(id_, (id[1] as char, kids, t, r)); Some(()) }; let mut parse = parse; parse(); }
            _ => {}
        }
    }
    if models.is_empty() { return Err(bad()); }
    let pal = pal.unwrap_or_else(|| { let l = [255u8, 204, 153, 102, 51, 0]; let mut p: Vec<V3> = vec![]; for r in l { for g in l { for b in l { p.push([r, g, b].map(|v| v as f32 / 255.0)); } } } p.truncate(215); for c in 0..4 { for v in [238u8, 221, 187, 170, 136, 119, 85, 68, 34, 17] { let v = v as f32 / 255.0; p.push(match c { 0 => [v, 0.0, 0.0], 1 => [0.0, v, 0.0], 2 => [0.0, 0.0, v], _ => [v; 3] }); } } p });
    let mut pack = Pack { mats: (0..256).map(|i| Mat::new(&i.to_string(), pal.get(i).copied().unwrap_or([0.8; 3]))).collect(), ..Default::default() };
    // أماكن النماذج من شجرة المشهد
    let mut uses: Vec<(usize, M)> = vec![]; if nodes.contains_key(&0) { let mut st = vec![(0, ONE, 0)]; while let Some((i, m, d)) = st.pop() { let Some((k, kids, t, r)) = nodes.get(&i).filter(|_| d < 64 && uses.len() < 2000) else { continue }; match k {
        'T' => { let (a, b) = ((r & 3) as usize, (r >> 2 & 3) as usize); let mut q = ONE; if a < 3 && b < 3 && a != b { q = [[0.0; 4]; 3]; let c = 3 - a - b; let s = |bit: u8| if r >> bit & 1 == 1 { -1.0 } else { 1.0 }; q[0][a] = s(4); q[1][b] = s(5); q[2][c] = s(6); } let t = t.map(|v| v as f32); st.extend(kids.iter().map(|k| (*k, mm(&m, &mm(&shift(t), &q)), d + 1))); }
        'G' => st.extend(kids.iter().map(|k| (*k, m, d + 1))), _ => uses.extend(kids.iter().map(|k| (*k as usize, m))) } } }
    if uses.is_empty() { uses = (0..models.len()).map(|i| (i, ONE)).collect(); }
    for (k, m) in uses {
        let Some((size, cells)) = models.get(k) else { continue }; let full: HashMap<[i32; 3], u8> = cells.iter().map(|c| ([c[0] as i32, c[1] as i32, c[2] as i32], c[3])).collect();
        let mut p = Piece::named("مكعبات"); let half = size.map(|s| (s / 2) as f32); let mut ids: HashMap<[i32; 3], u32> = HashMap::new();
        for c in cells { let o = [c[0] as i32, c[1] as i32, c[2] as i32]; for ax in 0..3 { for s in [0, 1] {
            let mut nb = o; nb[ax] += if s == 1 { 1 } else { -1 }; if full.contains_key(&nb) { continue; }
            let (u, v) = ((ax + 1) % 3, (ax + 2) % 3); let mut q = [[0, 0], [1, 0], [1, 1], [0, 1]].map(|e| { let mut z = o; z[ax] += s; z[u] += e[0]; z[v] += e[1]; *ids.entry(z).or_insert_with(|| { p.pos.push([0, 1, 2].map(|i| z[i] as f32 - half[i])); p.pos.len() as u32 - 1 }) }); if s == 0 { q.reverse(); }
            p.face(&q, &[], Some((c[3] as u32).saturating_sub(1)));
        } } }
        p.place(&mm(&Z_UP, &m)); pack.pieces.push(p);
    }
    Ok(pack)
}

// ───── 3DS ─────
fn tds(d: &[u8], files: &Files) -> R<Pack> {
    let mut pack = Pack::default(); let u16a = |b: &[u8], i: usize| b.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize); let fa = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0.0, |b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    fn chunks(b: &[u8]) -> Vec<(u16, &[u8])> { let (mut o, mut i) = (vec![], 0); while let Some(h) = b.get(i..i + 6) { let n = u32::from_le_bytes([h[2], h[3], h[4], h[5]]) as usize; if n < 6 { break; } let Some(c) = b.get(i + 6..(i + n).min(b.len())) else { break }; o.push((u16::from_le_bytes([h[0], h[1]]), c)); i += n; } o }
    let text = |b: &[u8]| String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(b)).into_owned();
    for (_, main) in chunks(d).into_iter().filter(|c| c.0 == 0x4d4d) { for (_, edit) in chunks(main).into_iter().filter(|c| c.0 == 0x3d3d) {
        for (id, b) in chunks(edit) {
            if id == 0xafff { let c = chunks(b); let name = c.iter().find(|x| x.0 == 0xa000).map_or(String::new(), |x| text(x.1)); let i = pack.mat(&name) as usize;
                if let Some(k) = c.iter().find(|x| x.0 == 0xa020) { for (t, v) in chunks(k.1) { if t == 0x11 && v.len() >= 3 { pack.mats[i].color = [v[0], v[1], v[2]].map(|x| x as f32 / 255.0); break; } else if t == 0x10 { pack.mats[i].color = [fa(v, 0), fa(v, 4), fa(v, 8)]; } } }
                if let Some(f) = c.iter().find(|x| x.0 == 0xa200).and_then(|k| chunks(k.1).iter().find(|x| x.0 == 0xa300).map(|x| text(x.1))) { if let Some(im) = pack.image(files, &f) { pack.mats[i].image = Some(im); pack.mats[i].color = [1.0; 3]; } }
            } else if id == 0x4000 { let name = text(b); let Some(rest) = b.get(name.len() + 1..) else { continue };
                for (_, t) in chunks(rest).into_iter().filter(|c| c.0 == 0x4100) { let c = chunks(t); let mut p = Piece::named(&name); let mut uv = vec![];
                    for (k, v) in &c { if *k == 0x4110 { p.pos = (0..u16a(v, 0)).map(|i| [fa(v, 2 + i * 12), fa(v, 6 + i * 12), fa(v, 10 + i * 12)]).collect(); } else if *k == 0x4140 { uv = (0..u16a(v, 0)).map(|i| [fa(v, 2 + i * 8), fa(v, 6 + i * 8)]).collect(); } }
                    for (_, v) in c.iter().filter(|x| x.0 == 0x4120) { let n = u16a(v, 0); let mut m = vec![None; n]; for (_, g) in chunks(v.get(2 + n * 8..).unwrap_or(&[])).into_iter().filter(|x| x.0 == 0x4130) { let name = text(g); let i = pack.mat(&name); let s = name.len() + 1; for k in 0..u16a(g, s) { if let Some(x) = m.get_mut(u16a(g, s + 2 + k * 2)) { *x = Some(i); } } }
                        for (f, mat) in m.iter().enumerate() { let t = [0, 2, 4].map(|k| u16a(v, 2 + f * 8 + k) as u32); let c: Vec<[f32; 2]> = t.iter().filter_map(|&i| uv.get(i as usize).copied()).collect(); p.face(&t, &c, *mat); } }
                    p.place(&Z_UP); pack.pieces.push(p); } }
        } } }
    Ok(pack)
}

// ───── DXF ─────
fn dxf(text: &str) -> R<Pack> {
    if text.starts_with("AutoCAD Binary") { return Err("DXF الثنائي ما مدعوم، احفظه نصي".into()); }
    let mut it = text.lines().map(|l| l.trim()); let mut g: Vec<(i32, &str)> = vec![]; while let (Some(c), Some(v)) = (it.next(), it.next()) { if let Ok(c) = c.parse() { g.push((c, v)); } }
    let mut p = Piece::named("مستورد"); let mut i = 0; let mut base = None::<u32>;
    while i < g.len() { if g[i].0 != 0 { i += 1; continue; } let kind = g[i].1; let e = (i + 1..g.len()).find(|&k| g[k].0 == 0).unwrap_or(g.len()); let b = &g[i + 1..e]; i = e; let f = |c: i32| b.iter().find(|x| x.0 == c).and_then(|x| x.1.parse::<f32>().ok());
        match kind {
            "3DFACE" => { let q: Vec<V3> = (0..4).filter_map(|k| Some([f(10 + k)?, f(20 + k)?, f(30 + k).unwrap_or(0.0)])).collect(); let s = p.pos.len() as u32; let n = if q.len() == 4 && q[3] == q[2] { 3 } else { q.len() }; p.pos.extend(&q[..n]); if n > 2 { p.face(&(s..s + n as u32).collect::<Vec<_>>(), &[], None); } }
            "POLYLINE" => base = (f(70).unwrap_or(0.0) as i32 & 64 != 0).then_some(p.pos.len() as u32), "SEQEND" => base = None,
            "VERTEX" => if let Some(s) = base { let fl = f(70).unwrap_or(0.0) as i32; if fl & 64 != 0 { p.pos.push([f(10).unwrap_or(0.0), f(20).unwrap_or(0.0), f(30).unwrap_or(0.0)]); } else if fl & 128 != 0 { let v: Vec<u32> = (71..75).filter_map(|c| f(c).map(|v| v.abs() as u32).filter(|v| *v > 0)).map(|v| s + v - 1).collect(); if v.len() > 2 { p.face(&v, &[], None); } } }
            "MESH" => { let s = p.pos.len() as u32; let mut k = b.iter().position(|x| x.0 == 92).unwrap_or(b.len()); let nv: usize = b.get(k).and_then(|x| x.1.parse().ok()).unwrap_or(0); let mut v = [0.0; 3]; while k < b.len() && p.pos.len() < s as usize + nv { match b[k].0 { 10 => v[0] = b[k].1.parse().unwrap_or(0.0), 20 => v[1] = b[k].1.parse().unwrap_or(0.0), 30 => { v[2] = b[k].1.parse().unwrap_or(0.0); p.pos.push(v); } _ => {} } k += 1; }
                let k = (k..b.len()).find(|&k| b[k].0 == 93).unwrap_or(b.len()); let n: usize = b.get(k).and_then(|x| x.1.parse().ok()).unwrap_or(0); let l: Vec<u32> = b[(k + 1).min(b.len())..].iter().take_while(|x| x.0 == 90).take(n).filter_map(|x| x.1.parse().ok()).collect(); let mut q = 0; while let Some(&c) = l.get(q) { if let Some(x) = l.get(q + 1..q + 1 + c as usize) { p.face(&x.iter().map(|v| v + s).collect::<Vec<_>>(), &[], None); } q += 1 + c as usize; } }
            _ => {}
        } }
    if p.tris.is_empty() { return Err("ملف DXF هذا مخطط مسطح، ما بيه مجسم".into()); }
    p.place(&Z_UP); Ok(Pack { pieces: vec![p], ..Default::default() })
}

// ───── ألعاب: MD2 و MD3 و SMD ─────
fn skin(pack: &mut Pack, files: &Files, names: &[String]) -> Option<u32> {
    let im = names.iter().find_map(|n| pack.image(files, n)).or_else(|| files.iter().find(|f| is_image(&f.0)).map(|f| f.0.clone()).and_then(|n| pack.image(files, &n)));
    let mut m = Mat::new("skin", if im.is_some() { [1.0; 3] } else { [0.8; 3] }); m.image = im; pack.mats.push(m); Some(pack.mats.len() as u32 - 1)
}
fn cstr(b: &[u8]) -> String { String::from_utf8_lossy(b.split(|c| *c == 0).next().unwrap_or(b)).into_owned() }
fn md2(d: &[u8], files: &Files) -> R<Pack> {
    let bad = || "ملف MD2 تالف".to_string(); let h: Vec<usize> = d.get(..68).ok_or_else(bad)?.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).collect(); let (sw, sh, nv, nst, nt) = (h[2].max(1) as f32, h[3].max(1) as f32, h[6], h[7], h[8]); if nv > 100_000 || nt > 1_000_000 { return Err(bad()); }
    let mut pack = Pack::default(); let mut p = Piece::named("شخصية"); let fr = d.get(h[14]..).and_then(|f| f.get(..40 + nv * 4)).ok_or_else(bad)?; let f = |i: usize| f32::from_le_bytes([fr[i], fr[i + 1], fr[i + 2], fr[i + 3]]); for v in fr[40..].chunks_exact(4) { p.pos.push([0, 1, 2].map(|k| v[k] as f32 * f(k * 4) + f(12 + k * 4))); }
    let names: Vec<String> = (0..h[5].min(32)).filter_map(|k| d.get(h[11] + k * 64..h[11] + k * 64 + 64)).map(cstr).collect(); let m = skin(&mut pack, files, &names); let s = |i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    for k in 0..nt { let at = h[13] + k * 12; let v = [0, 2, 1].map(|c| s(at + c * 2).unwrap_or(usize::MAX) as u32); let uv: Vec<[f32; 2]> = [0, 2, 1].iter().filter_map(|c| { let i = s(at + 6 + c * 2).filter(|i| *i < nst)?; Some([s(h[12] + i * 4)? as i16 as f32 / sw, 1.0 - s(h[12] + i * 4 + 2)? as i16 as f32 / sh]) }).collect(); p.face(&v, &uv, m); }
    p.place(&Z_UP); pack.pieces.push(p); Ok(pack)
}
fn md3(d: &[u8], files: &Files) -> R<Pack> {
    let bad = || "ملف MD3 تالف".to_string(); let w = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or_else(bad); let mut pack = Pack::default(); let (n, mut at) = (w(84)?, w(100)?);
    for _ in 0..n.min(64) { let name = cstr(d.get(at + 4..at + 68).ok_or_else(bad)?); let (ns, nv, nt) = (w(at + 76)?, w(at + 80)?, w(at + 84)?); let (ot, os, ou, ov, end) = (w(at + 88)?, w(at + 92)?, w(at + 96)?, w(at + 100)?, w(at + 104)?); if nv > 1_000_000 || nt > 1_000_000 { return Err(bad()); }
        let names: Vec<String> = (0..ns.min(16)).filter_map(|k| d.get(at + os + k * 68..at + os + k * 68 + 64)).map(cstr).collect(); let m = skin(&mut pack, files, &names); let mut p = Piece::named(&name); let mut uv = vec![];
        for k in 0..nv { let b = d.get(at + ov + k * 8..at + ov + k * 8 + 6).ok_or_else(bad)?; p.pos.push([0, 2, 4].map(|i| i16::from_le_bytes([b[i], b[i + 1]]) as f32 / 64.0)); uv.push([f32::from_bits(w(at + ou + k * 8)? as u32), 1.0 - f32::from_bits(w(at + ou + k * 8 + 4)? as u32)]); }
        for k in 0..nt { let t = [0, 2, 1].map(|c| w(at + ot + k * 12 + c * 4).unwrap_or(usize::MAX) as u32); let c: Vec<[f32; 2]> = t.iter().filter_map(|i| uv.get(*i as usize).copied()).collect(); p.face(&t, &c, m); }
        p.place(&Z_UP); pack.pieces.push(p); if end == 0 { break; } at += end; }
    Ok(pack)
}
fn smd(text: &str, files: &Files) -> R<Pack> {
    let mut pack = Pack::default(); let mut p = Piece::named("شخصية"); let mut l = text.lines().skip_while(|l| l.trim() != "triangles").skip(1); let mut pics: HashMap<String, u32> = HashMap::new();
    while let Some(m) = l.next().map(|m| m.trim()).filter(|m| *m != "end") { let id = match pics.get(m) { Some(i) => *i, None => { let i = pack.mat(m); let im = pack.image(files, m).or_else(|| pack.image(files, &format!("{m}.png"))); if im.is_some() { pack.mats[i as usize].image = im; pack.mats[i as usize].color = [1.0; 3]; } pics.insert(m.into(), i); i } };
        let s = p.pos.len() as u32; let mut uv = vec![]; for _ in 0..3 { let v = nums(l.next().ok_or("ملف SMD تالف")?); if v.len() < 9 { return Err("ملف SMD تالف".into()); } p.pos.push([v[1], v[2], v[3]]); uv.push([v[7], v[8]]); } p.face(&[s, s + 1, s + 2], &uv, Some(id)); }
    p.place(&Z_UP); pack.pieces.push(p); Ok(pack)
}

// ───── AC3D ─────
fn ac3d(text: &str, files: &Files) -> R<Pack> {
    let mut pack = Pack::default(); let mut l = text.lines().skip(1); let mut mats = 0u32;
    struct O { m: M, left: usize } let mut stack: Vec<O> = vec![]; let mut p = Piece::default(); let mut m = ONE; let mut tex = None::<usize>; let mut pair: HashMap<(u32, usize), u32> = HashMap::new(); let mut smat = 0u32;
    let quoted = |s: &str| s.trim().trim_matches('"').to_string();
    while let Some(line) = l.next() { let (w, r) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match w {
            "MATERIAL" => { let v: Vec<&str> = r.split_whitespace().collect(); let k = v.iter().position(|x| *x == "rgb"); let c = k.and_then(|k| v3(&nums(&v[k + 1..(k + 4).min(v.len())].join(" ")))).unwrap_or([0.8; 3]); let mut o = Mat::new(&format!("ac{mats}"), c); if let Some(t) = v.iter().position(|x| *x == "trans").and_then(|k| v.get(k + 1)?.parse::<f32>().ok()) { o.alpha = 1.0 - t; } pack.mats.insert(mats as usize, o); mats += 1; }
            "OBJECT" => { p = Piece::named("مستورد"); tex = None; m = stack.last().map_or(ONE, |s| s.m); } "name" => p.name = quoted(r), "texture" => tex = pack.image(files, &quoted(r)), "data" => { l.next(); }
            "loc" => if let Some(t) = v3(&nums(r)) { m = mm(&m, &shift(t)); } "rot" => { let v = nums(r); if v.len() >= 9 { m = mm(&m, &[[v[0], v[3], v[6], 0.0], [v[1], v[4], v[7], 0.0], [v[2], v[5], v[8], 0.0]]); } }
            "numvert" => for _ in 0..r.trim().parse::<usize>().unwrap_or(0) { p.pos.push(v3(&nums(l.next().ok_or("ملف AC تالف")?)).ok_or("ملف AC تالف")?); }
            "SURF" => smat = 0, "mat" => smat = r.trim().parse().unwrap_or(0),
            "refs" => { let (mut v, mut uv) = (vec![], vec![]); for _ in 0..r.trim().parse::<usize>().unwrap_or(0) { let q = nums(l.next().ok_or("ملف AC تالف")?); if q.is_empty() { return Err("ملف AC تالف".into()); } v.push(q[0] as u32); uv.push([q.get(1).copied().unwrap_or(0.0), q.get(2).copied().unwrap_or(0.0)]); } let id = match tex { None => smat, Some(t) => *pair.entry((smat, t)).or_insert_with(|| { let mut o = pack.mats.get(smat as usize).cloned().unwrap_or(Mat::new("", [1.0; 3])); o.image = Some(t); pack.mats.push(o); pack.mats.len() as u32 - 1 }) }; p.face(&v, &uv, Some(id)); }
            "kids" => { if !p.tris.is_empty() { let mut q = std::mem::take(&mut p); q.place(&m); pack.pieces.push(q); } let n = r.trim().parse().unwrap_or(0); if let Some(s) = stack.last_mut() { s.left = s.left.saturating_sub(1); } if n > 0 { stack.push(O { m, left: n }); } else { while stack.last().is_some_and(|s| s.left == 0) { stack.pop(); } } }
            _ => {}
        } }
    Ok(pack)
}

// ───── DirectX ‎.x النصي ─────
fn xfile(d: &[u8], files: &Files) -> R<Pack> {
    if d.get(8..11) != Some(b"txt") { return Err("ملف X الثنائي ما مدعوم، احفظه نصي".into()); }
    let text = String::from_utf8_lossy(d.get(16..).unwrap_or(&[])); let mut t: Vec<String> = vec![]; let mut it = text.chars().peekable();
    while let Some(c) = it.next() { if c == '#' || (c == '/' && it.peek() == Some(&'/')) { for e in it.by_ref() { if e == '\n' { break; } } } else if c == '"' { let mut s = String::from("\""); for e in it.by_ref() { if e == '"' { break; } s.push(e); } t.push(s); } else if c == '{' || c == '}' { t.push(c.to_string()); } else if !c.is_whitespace() && c != ';' && c != ',' { let mut s = String::from(c); while let Some(&e) = it.peek() { if e.is_whitespace() || "{};,".contains(e) { break; } s.push(e); it.next(); } t.push(s); } }
    struct B { kind: String, name: String, v: Vec<String>, kids: Vec<B> }
    fn block(t: &[String], i: &mut usize, d: usize) -> Option<B> { let kind = t.get(*i)?.clone(); *i += 1; let mut name = String::new(); if t.get(*i)? != "{" { name = t[*i].clone(); *i += 1; } if t.get(*i)? != "{" || d > 200 { return None; } *i += 1; let mut b = B { kind, name, v: vec![], kids: vec![] };
        while *i < t.len() && t[*i] != "}" { if t[*i] == "{" { b.kids.push(B { kind: "ref".into(), name: t.get(*i + 1)?.clone(), v: vec![], kids: vec![] }); *i += 3; } else if t[*i].starts_with(|c: char| c.is_ascii_alphabetic()) && (t.get(*i + 1)? == "{" || t.get(*i + 2)? == "{") { b.kids.push(block(t, i, d + 1)?); } else { b.v.push(t[*i].clone()); *i += 1; } } *i += 1; Some(b) }
    let (mut i, mut all) = (0, vec![]); while i < t.len() { let s = i; match block(&t, &mut i, 0) { Some(b) => all.push(b), None => i = s + 1 } }
    fn mat(b: &B, pack: &mut Pack, files: &Files) -> u32 { let v: Vec<f32> = b.v.iter().filter_map(|x| x.parse().ok()).collect(); let i = pack.mats.len(); pack.mats.push(Mat::new(&format!("x:{}:{i}", b.name), v3(&v).unwrap_or([0.8; 3]))); if let Some(f) = b.kids.iter().find(|k| k.kind.starts_with("TextureFile") || k.kind.starts_with("TextureFilename")).and_then(|k| k.v.first()) { let im = pack.image(files, f.trim_start_matches('"')); pack.mats[i].image = im; } i as u32 }
    fn walk(b: &B, m: M, pack: &mut Pack, files: &Files, named: &HashMap<String, u32>) -> Option<()> {
        match b.kind.as_str() {
            "Frame" => { let m = b.kids.iter().find(|k| k.kind == "FrameTransformMatrix").map_or(m, |k| mm(&m, &cols(&k.v.iter().filter_map(|x| x.parse().ok()).collect::<Vec<f32>>()))); for k in &b.kids { walk(k, m, pack, files, named); } }
            "Mesh" => { let v: Vec<f32> = b.v.iter().filter_map(|x| x.parse().ok()).collect(); let n = *v.first()? as usize; let mut p = Piece::named(if b.name.is_empty() { "مستورد" } else { &b.name }); p.pos = threes(v.get(1..1 + n.checked_mul(3)?)?);
                let uv: Vec<[f32; 2]> = b.kids.iter().find(|k| k.kind == "MeshTextureCoords").map_or(vec![], |k| k.v.iter().skip(1).filter_map(|x| x.parse().ok()).collect::<Vec<f32>>().chunks_exact(2).map(|c| [c[0], 1.0 - c[1]]).collect()); let ml = b.kids.iter().find(|k| k.kind == "MeshMaterialList"); let ids: Vec<u32> = ml.map_or(vec![], |k| k.kids.iter().filter_map(|k| if k.kind == "Material" { Some(mat(k, pack, files)) } else { named.get(&k.name).copied() }).collect()); let fm: Vec<usize> = ml.map_or(vec![], |k| k.v.iter().skip(2).filter_map(|x| x.parse().ok()).collect());
                let mut at = 1 + n * 3; let nf = *v.get(at)? as usize; at += 1; for f in 0..nf { let c = *v.get(at)? as usize; let mut q: Vec<u32> = v.get(at + 1..at + 1 + c)?.iter().map(|x| *x as u32).collect(); at += 1 + c; q.reverse(); let c: Vec<[f32; 2]> = q.iter().filter_map(|i| uv.get(*i as usize).copied()).collect(); p.face(&q, &c, ids.get(fm.get(f).copied().unwrap_or(0)).copied()); }
                // نظام دايركت إكس يد يسار: نقلب Z
                p.place(&m); for q in &mut p.pos { q[2] = -q[2]; } pack.pieces.push(p); }
            _ => {}
        } Some(()) }
    let mut pack = Pack::default(); let named: HashMap<String, u32> = all.iter().filter(|b| b.kind == "Material").map(|b| (b.name.clone(), mat(b, &mut pack, files))).collect(); for b in &all { walk(b, ONE, &mut pack, files, &named); }
    Ok(pack)
}

// ───── LightWave ─────
fn lwo(d: &[u8]) -> R<Pack> {
    let mut pack = Pack::default(); let mut i = 12; let mut tags: Vec<String> = vec![]; let mut p = Piece::named("مستورد"); let mut first = 0usize; let be = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let text = |b: &[u8]| { let s = cstr(b); let n = (s.len() + 2) & !1; (s, n) };
    while let Some(id) = d.get(i..i + 4) { let n = be(d, i + 4) as usize; let Some(b) = d.get(i + 8..(i + 8).saturating_add(n)) else { break }; i += 8 + n + (n & 1);
        match id {
            b"TAGS" => { let mut k = 0; while k < b.len() { let (s, n) = text(&b[k..]); pack.mat(&s); tags.push(s); k += n; } } b"LAYR" => { if !p.tris.is_empty() { pack.pieces.push(std::mem::replace(&mut p, Piece::named("مستورد"))); } else { p = Piece::named("مستورد"); } }
            b"PNTS" => { first = p.pos.len(); p.pos.extend(b.chunks_exact(12).map(|c| [f32::from_bits(be(c, 0)), f32::from_bits(be(c, 4)), -f32::from_bits(be(c, 8))])); }
            b"POLS" if matches!(b.get(..4), Some(b"FACE" | b"PTCH" | b"SUBD")) => { let mut k = 4; let mut mark = 0u32; let mut poly = vec![]; while k + 2 <= b.len() { let c = (u16::from_be_bytes([b[k], b[k + 1]]) & 0x3ff) as usize; k += 2; poly.clear(); for _ in 0..c { let Some(&h) = b.get(k) else { break }; if h == 0xff { poly.push((be(b, k) & 0xff_ffff) + first as u32); k += 4; } else { poly.push(b.get(k..k + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as u32) + first as u32); k += 2; } } poly.reverse(); if poly.len() > 2 { p.face(&poly, &[], Some(0x4000_0000 + mark)); } mark += 1; } }
            b"PTAG" if b.starts_with(b"SURF") => { let mut of: HashMap<u32, u32> = HashMap::new(); let mut k = 4; while k + 2 < b.len() { let a = if b[k] == 0xff { let v = be(b, k) & 0xff_ffff; k += 4; v } else { let v = u16::from_be_bytes([b[k], b[k + 1]]) as u32; k += 2; v }; let t = b.get(k..k + 2).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as u32); k += 2; of.insert(a, t); } for m in &mut p.mat { if *m >= 0x4000_0000 && *m != u32::MAX { *m = of.get(&(*m - 0x4000_0000)).copied().unwrap_or(u32::MAX); } } }
            b"SURF" => { let (name, n) = text(b); let m = pack.mat(&name) as usize; let mut k = n + b.get(n..).map_or(0, |b| text(b).1); while let Some(t) = b.get(k..k + 4) { let l = b.get(k + 4..k + 6).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as usize); if t == b"COLR" { if let Some(c) = b.get(k + 6..k + 18) { pack.mats[m].color = [0, 4, 8].map(|i| f32::from_bits(be(c, i))); } } k += 6 + l + (l & 1); } }
            _ => {}
        } }
    pack.pieces.push(p); Ok(pack)
}
