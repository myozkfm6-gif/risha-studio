//! قارئ ملفات فوتوشوب (PSD) حسب مواصفات Adobe المنشورة: كل طبقة نقطية تصير طبقة صورة بريشة،
//! ويا الشفافية والإخفاء ونمط الدمج والقص بالطبقة الي تحت والمجلدات. المدعوم: RGB بعمق 8 بت (الأشهر).
use super::Imported;
use super::raster::{fit, image_layer};
use crate::model::*;
use crate::raster::{encode_png, Rgba};

struct R<'a> { b: &'a [u8], i: usize }
impl<'a> R<'a> {
    fn need(&self, n: usize) -> Result<(), String> { if self.i + n > self.b.len() { Err("ملف PSD مقطوع".into()) } else { Ok(()) } }
    fn u8(&mut self) -> Result<u8, String> { self.need(1)?; self.i += 1; Ok(self.b[self.i - 1]) }
    fn u16(&mut self) -> Result<u16, String> { self.need(2)?; self.i += 2; Ok(u16::from_be_bytes([self.b[self.i - 2], self.b[self.i - 1]])) }
    fn i16(&mut self) -> Result<i16, String> { Ok(self.u16()? as i16) }
    fn u32(&mut self) -> Result<u32, String> { self.need(4)?; self.i += 4; Ok(u32::from_be_bytes(self.b[self.i - 4..self.i].try_into().unwrap())) }
    fn i32(&mut self) -> Result<i32, String> { Ok(self.u32()? as i32) }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], String> { self.need(n)?; self.i += n; Ok(&self.b[self.i - n..self.i]) }
    fn skip(&mut self, n: usize) -> Result<(), String> { self.bytes(n).map(|_| ()) }
}

/// فك PackBits (ضغط RLE مال فوتوشوب).
fn packbits(src: &[u8], out: &mut Vec<u8>, want: usize) {
    let mut i = 0;
    while i < src.len() && out.len() < want {
        let n = src[i] as i8; i += 1;
        if n >= 0 { let c = n as usize + 1; let e = (i + c).min(src.len()); out.extend_from_slice(&src[i..e]); i = e; }
        else if n != -128 { let c = (-(n as i32)) as usize + 1; if i < src.len() { out.extend(std::iter::repeat(src[i]).take(c)); } i += 1; }
    }
    out.resize(want, 0);
}

struct Rec { top: i32, left: i32, bottom: i32, right: i32, chans: Vec<(i16, u32)>, blend: [u8; 4], opacity: u8, clipping: u8, hidden: bool, name: String, section: u32 }

pub fn is_psd(b: &[u8]) -> bool { b.starts_with(b"8BPS") }

pub fn import(title: &str, b: &[u8]) -> Result<Imported, String> {
    let mut r = R { b, i: 4 };
    let version = r.u16()?;
    if version == 2 { return Err("ملف PSB (فوتوشوب الكبير) مو مدعوم: احفظه PSD عادي".into()); }
    if version != 1 { return Err("نسخة PSD غير معروفة".into()); }
    r.skip(6)?;
    let _channels = r.u16()?;
    let (h, w) = (r.u32()?, r.u32()?);
    let depth = r.u16()?;
    let mode = r.u16()?;
    if depth != 8 { return Err(format!("ملف PSD بعمق {depth} بت: احفظه 8 بت (Image ▸ Mode ▸ 8 Bits/Channel) وافتحه")); }
    if mode != 3 { return Err("ملف PSD مو RGB: حوّله لـRGB (Image ▸ Mode ▸ RGB Color) وافتحه".into()); }
    let l = r.u32()? as usize; r.skip(l)?; // بيانات الألوان
    let l = r.u32()? as usize; r.skip(l)?; // موارد الصورة
    let lm_len = r.u32()? as usize;
    let lm_end = r.i + lm_len;
    if lm_len == 0 { return Err("ملف PSD بدون طبقات (صورة مسطحة): افتحه كـPNG".into()); }
    let li_len = r.u32()? as usize;
    let li_end = r.i + li_len;
    if li_len == 0 { return Err("ملف PSD بدون طبقات".into()); }
    let count = r.i16()?.unsigned_abs() as usize;
    let mut recs = vec![];
    for _ in 0..count {
        let (top, left, bottom, right) = (r.i32()?, r.i32()?, r.i32()?, r.i32()?);
        let nch = r.u16()? as usize;
        let mut chans = vec![];
        for _ in 0..nch { chans.push((r.i16()?, r.u32()?)); }
        if r.bytes(4)? != b"8BIM" { return Err("طبقة PSD تالفة".into()); }
        let blend: [u8; 4] = r.bytes(4)?.try_into().unwrap();
        let opacity = r.u8()?; let clipping = r.u8()?; let flags = r.u8()?; r.skip(1)?;
        let extra = r.u32()? as usize; let extra_end = r.i + extra;
        let ml = r.u32()? as usize; r.skip(ml)?;
        let bl = r.u32()? as usize; r.skip(bl)?;
        let nl = r.u8()? as usize; let name_raw = r.bytes(nl)?.to_vec();
        let pad = (4 - (nl + 1) % 4) % 4; r.skip(pad)?;
        let mut name = String::from_utf8_lossy(&name_raw).to_string();
        let mut section = 0;
        // معلومات إضافية: الاسم بالعربي (luni) والمجلدات (lsct)
        while r.i + 12 <= extra_end {
            let sig = r.bytes(4)?; if sig != b"8BIM" && sig != b"8B64" { break; }
            let key: [u8; 4] = r.bytes(4)?.try_into().unwrap();
            let len = r.u32()? as usize; let start = r.i;
            match &key {
                b"luni" => { let n = r.u32()? as usize; let mut u = vec![]; for _ in 0..n { u.push(r.u16()?); } name = String::from_utf16_lossy(&u).trim_end_matches('\0').to_string(); }
                b"lsct" | b"lsdk" => { section = r.u32()?; }
                _ => {}
            }
            r.i = start + len; if r.i > extra_end { break; }
        }
        r.i = extra_end;
        recs.push(Rec { top, left, bottom, right, chans, blend, opacity, clipping, hidden: flags & 2 != 0, name, section });
    }
    // بيانات القنوات لكل طبقة بنفس الترتيب
    let mut pixels: Vec<Option<Rgba>> = vec![];
    for rec in &recs {
        let (lw, lh) = ((rec.right - rec.left).max(0) as usize, (rec.bottom - rec.top).max(0) as usize);
        let mut img = if lw > 0 && lh > 0 && lw * lh <= 64_000_000 { Some(Rgba { w: lw as u32, h: lh as u32, px: vec![255; lw * lh * 4] }) } else { None };
        for &(id, len) in &rec.chans {
            let start = r.i; let len = len as usize;
            let data = r.bytes(len)?;
            if len < 2 { continue; }
            let Some(im) = img.as_mut() else { continue };
            let k = match id { 0 => 0, 1 => 1, 2 => 2, -1 => 3, _ => { let _ = start; continue } };
            let comp = u16::from_be_bytes([data[0], data[1]]);
            let mut plane = Vec::with_capacity(lw * lh);
            match comp {
                0 => { plane.extend_from_slice(&data[2..(2 + lw * lh).min(data.len())]); plane.resize(lw * lh, 0); }
                1 => {
                    let rows = lh; let counts = &data[2..(2 + rows * 2).min(data.len())];
                    let mut p = 2 + rows * 2;
                    for y in 0..rows {
                        let c = counts.get(y * 2..y * 2 + 2).map_or(0, |v| u16::from_be_bytes([v[0], v[1]]) as usize);
                        let mut row = Vec::with_capacity(lw);
                        packbits(&data[p.min(data.len())..(p + c).min(data.len())], &mut row, lw);
                        plane.extend_from_slice(&row); p += c;
                    }
                }
                _ => return Err("طبقة PSD مضغوطة بطريقة ZIP: احفظ الملف بدون ضغط (أو بالإعداد الافتراضي) وافتحه".into()),
            }
            for (i, v) in plane.iter().enumerate() { im.px[i * 4 + k] = *v; }
        }
        pixels.push(img);
    }
    let _ = lm_end; let _ = li_end;
    let (sw, sh, k) = fit(w, h);
    let mut im = Imported::new("Photoshop PSD", title, sw, sh, 24, 24);
    // ترتيب PSD من الأسفل للأعلى، مثل ريشة. المجلدات: نهاية المجلد (3) تفتحه، وسجل المجلد (1/2) يسكره ويعطي اسمه
    let mut open: Vec<Vec<usize>> = vec![];
    let mut groups: Vec<Vec<String>> = vec![vec![]; recs.len()];
    let mut ids: Vec<Option<Id>> = vec![None; recs.len()];
    for i in 0..recs.len() {
        let rec = &recs[i];
        match rec.section {
            3 => { open.push(vec![]); continue; }
            1 | 2 => { if let Some(kids) = open.pop() { for c in &kids { groups[*c].insert(0, rec.name.clone()); } if let Some(p) = open.last_mut() { p.extend(kids); } } continue; }
            _ => {}
        }
        let Some(px) = pixels[i].take() else { continue };
        // نقص الأطراف الشفافة كلها؟ لا: نحافظ على مكان الطبقة مثل ما هو
        let png = encode_png(&px);
        let a = im.add_png(&rec.name, px.w, px.h, png);
        let cx = (rec.left as f32 + px.w as f32 / 2.0) * k; let cy = (rec.top as f32 + px.h as f32 / 2.0) * k;
        let lid = image_layer(&mut im, &rec.name, a, vec![[0.0, 0.0, px.w as f32, px.h as f32]], cx, cy, k);
        ids[i] = Some(lid);
        if let Some(o) = open.last_mut() { o.push(i); }
        let l = im.doc.layers.iter_mut().find(|l| l.id == lid).unwrap();
        l.opacity = rec.opacity as f32 / 255.0;
        l.visible = !rec.hidden;
        l.blend = match &rec.blend {
            b"mul " => Blend::Multiply, b"scrn" => Blend::Screen, b"over" => Blend::Overlay, b"dark" => Blend::Darken, b"lite" => Blend::Lighten,
            b"div " => Blend::ColorDodge, b"idiv" => Blend::ColorBurn, b"hLit" => Blend::HardLight, b"sLit" => Blend::SoftLight,
            b"diff" => Blend::Difference, b"smud" => Blend::Exclusion, b"hue " => Blend::Hue, b"sat " => Blend::Saturation,
            b"colr" => Blend::Color, b"lum " => Blend::Luminosity, b"lddg" => Blend::Add,
            b"norm" | b"pass" => Blend::Normal,
            other => { im.notes.push(format!("نمط دمج «{}» بطبقة «{}» صار عادي", String::from_utf8_lossy(other), rec.name)); Blend::Normal }
        };
    }
    // المجلدات والقص بالطبقة الي تحت (القص بفوتوشوب على أقرب طبقة مو مقصوصة تحتها)
    let mut base: Option<Id> = None;
    for i in 0..recs.len() {
        let Some(lid) = ids[i] else { continue };
        let clip = recs[i].clipping == 1;
        let l = im.doc.layers.iter_mut().find(|l| l.id == lid).unwrap();
        if !groups[i].is_empty() { l.group = Some(groups[i].join("/")); }
        if clip { if let Some(b) = base { l.clip = Some(b); } } else { base = Some(lid); }
    }
    if ids.iter().all(|x| x.is_none()) { return Err("ملف PSD ما بيه طبقات صور نكدر نقراها (طبقات نص/أشكال لازم تتحول لنقطية: Layer ▸ Rasterize)".into()); }
    let n = ids.iter().flatten().count();
    im.notes.push(format!("انفتحت {n} طبقة من فوتوشوب"));
    Ok(im)
}
