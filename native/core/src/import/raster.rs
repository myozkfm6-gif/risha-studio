//! الصور: PNG/JPG/WebP (صورة وحدة)، GIF (كل إطاراته بتوقيتها)، تسلسل PNG، و OpenRaster (طبقات).
use super::Imported;
use crate::model::*;
use crate::raster::{decode_png, encode_png, Rgba};
use std::collections::HashMap;

pub(crate) fn decode_any(b: &[u8]) -> Result<Rgba, String> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return decode_png(b).ok_or_else(|| "PNG تالف".to_string());
    }
    if b.starts_with(&[0xFF, 0xD8]) {
        let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(b));
        let px = d.decode().map_err(|e| format!("JPG تالف: {e}"))?;
        let info = d.info().ok_or("JPG بدون معلومات")?;
        let px = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            jpeg_decoder::PixelFormat::L8 => px.iter().flat_map(|&g| [g, g, g, 255]).collect(),
            jpeg_decoder::PixelFormat::CMYK32 => px.chunks(4).flat_map(|c| {
                let k = 255 - c[3] as u32;
                [((255 - c[0] as u32) * k / 255) as u8, ((255 - c[1] as u32) * k / 255) as u8, ((255 - c[2] as u32) * k / 255) as u8, 255]
            }).collect(),
            _ => return Err("صيغة JPG غير مدعومة".into()),
        };
        return Ok(Rgba { w: info.width as u32, h: info.height as u32, px });
    }
    if b.len() > 12 && &b[8..12] == b"WEBP" {
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(b)).map_err(|e| format!("WebP تالف: {e}"))?;
        let (w, h) = d.dimensions();
        let mut buf = vec![0u8; d.output_buffer_size().ok_or("WebP كبير")?];
        d.read_image(&mut buf).map_err(|e| format!("WebP تالف: {e}"))?;
        let px = if d.has_alpha() { buf } else { buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect() };
        return Ok(Rgba { w, h, px });
    }
    Err("صيغة صورة غير معروفة".into())
}

/// حجم مشهد مناسب للصورة (أطول ضلع ≤ 1920).
pub(super) fn fit(w: u32, h: u32) -> (u32, u32, f32) {
    let k = (1920.0 / w.max(h) as f32).min(1.0);
    (((w as f32 * k).round() as u32).max(16), ((h as f32 * k).round() as u32).max(16), k)
}

pub(super) fn image_layer(im: &mut Imported, name: &str, asset: Id, regions: Vec<[f32; 4]>, cx: f32, cy: f32, k: f32) -> Id {
    let id = im.doc.alloc();
    let mut l = Layer::new_draw(id, name);
    l.kind = LayerKind::Image;
    l.cells.clear();
    l.image = Some(ImagePart { asset, regions, region: 0, x: cx, y: cy, rot: 0.0, sx: k, sy: k, mesh: None });
    im.doc.layers.push(l);
    id
}

pub fn still(title: &str, b: &[u8]) -> Result<Imported, String> {
    let img = decode_any(b)?;
    let (w, h, k) = fit(img.w, img.h);
    let mut im = Imported::new("صورة", title, w, h, 24, 24);
    let a = im.add_png(title, img.w, img.h, encode_png(&img));
    image_layer(&mut im, title, a, vec![[0.0, 0.0, img.w as f32, img.h as f32]], w as f32 / 2.0, h as f32 / 2.0, k);
    Ok(im)
}

/// إطارات متتالية → ورقة إطارات وحدة + مفاتيح تبديل خطوة بخطوة على الخط الزمني.
fn frames_to_layer(im: &mut Imported, name: &str, frames: &[Rgba], delays_cs: &[u32], k: f32, cx: f32, cy: f32) -> u32 {
    let (fw, fh) = (frames[0].w, frames[0].h);
    let cols = ((frames.len() as f32).sqrt().ceil() as u32).max(1).min((8192 / fw).max(1));
    let rows = (frames.len() as u32 + cols - 1) / cols;
    let mut sheet = Rgba { w: fw * cols, h: fh * rows, px: vec![0; (fw * cols * fh * rows * 4) as usize] };
    let mut regions = vec![];
    for (i, f) in frames.iter().enumerate() {
        let (ox, oy) = ((i as u32 % cols) * fw, (i as u32 / cols) * fh);
        for y in 0..fh.min(f.h) {
            let src = (y * f.w * 4) as usize;
            let dst = (((oy + y) * sheet.w + ox) * 4) as usize;
            let n = (fw.min(f.w) * 4) as usize;
            sheet.px[dst..dst + n].copy_from_slice(&f.px[src..src + n]);
        }
        regions.push([ox as f32, oy as f32, fw as f32, fh as f32]);
    }
    let a = im.add_png(name, sheet.w, sheet.h, encode_png(&sheet));
    let lid = image_layer(im, name, a, regions, cx, cy, k);
    let fps = im.doc.fps as f32;
    let mut t = 0.0f32;
    let mut keys = vec![];
    for (i, d) in delays_cs.iter().enumerate() {
        keys.push(super::key((t * fps).round(), i as f32, Interp::Step));
        t += (*d).max(2) as f32 / 100.0;
    }
    im.doc.tracks.push(Track { target: Target::Layer(lid), channel: Channel::Frame, keys });
    ((t * fps).round() as u32).max(1)
}

pub fn gif(title: &str, b: &[u8]) -> Result<Imported, String> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::RGBA);
    let mut d = opts.read_info(std::io::Cursor::new(b)).map_err(|e| format!("GIF تالف: {e}"))?;
    let (w, h) = (d.width() as u32, d.height() as u32);
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    let mut frames = vec![];
    let mut delays = vec![];
    while let Some(f) = d.read_next_frame().map_err(|e| format!("GIF تالف: {e}"))? {
        let prev = canvas.clone();
        for y in 0..f.height as u32 {
            for x in 0..f.width as u32 {
                let (cx, cy) = (f.left as u32 + x, f.top as u32 + y);
                if cx >= w || cy >= h { continue; }
                let s = ((y * f.width as u32 + x) * 4) as usize;
                if f.buffer[s + 3] > 0 {
                    let o = ((cy * w + cx) * 4) as usize;
                    canvas[o..o + 4].copy_from_slice(&f.buffer[s..s + 4]);
                }
            }
        }
        frames.push(Rgba { w, h, px: canvas.clone() });
        delays.push(if f.delay == 0 { 10 } else { f.delay as u32 });
        match f.dispose {
            gif::DisposalMethod::Background => {
                for y in 0..f.height as u32 {
                    for x in 0..f.width as u32 {
                        let (cx, cy) = (f.left as u32 + x, f.top as u32 + y);
                        if cx < w && cy < h { let o = ((cy * w + cx) * 4) as usize; canvas[o..o + 4].fill(0); }
                    }
                }
            }
            gif::DisposalMethod::Previous => canvas = prev,
            _ => {}
        }
        if frames.len() >= 400 { break; }
    }
    if frames.is_empty() { return Err("GIF بدون إطارات".into()); }
    let (sw, sh, k) = fit(w, h);
    let mut im = Imported::new("GIF", title, sw, sh, 24, 1);
    let n = frames.len();
    let total = frames_to_layer(&mut im, title, &frames, &delays, k, sw as f32 / 2.0, sh as f32 / 2.0);
    im.doc.frames = total;
    im.doc.meta.insert("anim.GIF".into(), format!("0-{}", total.saturating_sub(1)));
    im.notes.push(format!("{n} إطار بتوقيتها الأصلي"));
    Ok(im)
}

pub fn sequence(title: &str, files: &[&[u8]]) -> Result<Imported, String> {
    let frames: Vec<Rgba> = files.iter().take(400).map(|b| decode_any(b)).collect::<Result<_, _>>()?;
    let (w, h) = (frames[0].w, frames[0].h);
    if frames.iter().any(|f| f.w != w || f.h != h) {
        return Err("الإطارات مو بنفس الحجم".into());
    }
    let (sw, sh, k) = fit(w, h);
    let mut im = Imported::new("تسلسل صور", title, sw, sh, 24, 1);
    let delays = vec![100 / 12; frames.len()];
    let total = frames_to_layer(&mut im, title, &frames, &delays, k, sw as f32 / 2.0, sh as f32 / 2.0);
    im.doc.frames = total;
    im.notes.push(format!("{} إطار بسرعة 12 إطار/ثانية", frames.len()));
    Ok(im)
}

/// صور مختلفة سوية → لوحة مراجع: كل صورة طبقة وحدها مرتبة بصفوف، تنسحب وتنخفي.
pub fn board(title: &str, files: &[(&str, &[u8])]) -> Result<Imported, String> {
    let mut im = Imported::new("لوحة صور", title, 1920, 1080, 24, 24);
    let (mut bad, mut imgs) = (vec![], vec![]);
    for (n, b) in files.iter().take(60) {
        // نصغّر الصور الضخمة حتى تنفتح على أي جهاز
        match decode_any(b) { Ok(i) => { let i = super::maya::shrink(i, 2048); let id = im.add_png(n, i.w, i.h, encode_png(&i)); imgs.push((*n, id, i.w as f32, i.h as f32)); } Err(e) => bad.push(format!("{n}: {e}")) }
    }
    if imgs.is_empty() { return Err(format!("ولا صورة بالحزمة انقرت: {}", bad.join(" | "))); }
    let cols = (imgs.len() as f32 * 1.4).sqrt().ceil().max(1.0) as usize;
    let rows = (imgs.len() + cols - 1) / cols;
    let (cw, ch) = (1920.0 / cols as f32, 1080.0 / rows as f32);
    let total = imgs.len();
    for (i, (n, id, w, h)) in imgs.into_iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        // آخر صف ناقص يتوسط
        let in_row = if r == rows - 1 { total - r * cols } else { cols };
        let x = (c as f32 + 0.5 + (cols - in_row) as f32 / 2.0) * cw;
        let k = ((cw - 24.0) / w).min((ch - 24.0) / h);
        image_layer(&mut im, n.rsplit_once('.').map_or(n, |x| x.0), id, vec![[0.0, 0.0, w, h]], x, (r as f32 + 0.5) * ch, k);
    }
    im.notes.push(format!("{total} صور انفتحت كلوحة مراجع: كل صورة طبقة وحدها (الملف بيه صور بس، ما بيه مشروع أو عظام)"));
    if !bad.is_empty() { im.notes.push(format!("ما انقرت: {}", bad.join(" | "))); }
    Ok(im)
}

/// OpenRaster (Krita/MyPaint/GIMP): كل طبقة تبقى طبقة بموضعها وشفافيتها وظهورها.
pub fn ora(title: &str, files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let stack = files.get("stack.xml").ok_or("OpenRaster بدون stack.xml")?;
    let s = String::from_utf8_lossy(stack);
    let doc = roxmltree::Document::parse(&s).map_err(|e| format!("stack.xml تالف: {e}"))?;
    let img = doc.descendants().find(|n| n.has_tag_name("image")).ok_or("stack.xml بدون image")?;
    let w: u32 = img.attribute("w").and_then(|v| v.parse().ok()).unwrap_or(1280);
    let h: u32 = img.attribute("h").and_then(|v| v.parse().ok()).unwrap_or(720);
    let (sw, sh, k) = fit(w, h);
    let mut im = Imported::new("OpenRaster", title, sw, sh, 24, 24);
    // ترتيب ORA: الأعلى أولاً، وريشة من الأسفل للأعلى
    let mut list = vec![];
    for n in img.descendants().filter(|n| n.has_tag_name("layer")) {
        let group: Vec<String> = n.ancestors().filter(|a| a.has_tag_name("stack")).filter_map(|a| a.attribute("name").map(String::from)).collect();
        list.push((n, group));
    }
    for (n, group) in list.into_iter().rev() {
        let Some(src) = n.attribute("src") else { continue };
        let Some(b) = files.get(src) else { im.notes.push(format!("طبقة ناقصة: {src}")); continue };
        let Ok(px) = decode_any(b) else { im.notes.push(format!("ما انقرت: {src}")); continue };
        let x: f32 = n.attribute("x").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let y: f32 = n.attribute("y").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let name = n.attribute("name").unwrap_or(src).to_string();
        let a = im.add_png(&name, px.w, px.h, encode_png(&px));
        let lid = image_layer(&mut im, &name, a, vec![[0.0, 0.0, px.w as f32, px.h as f32]], (x + px.w as f32 / 2.0) * k, (y + px.h as f32 / 2.0) * k, k);
        let l = im.doc.layers.iter_mut().find(|l| l.id == lid).unwrap();
        l.opacity = n.attribute("opacity").and_then(|v| v.parse().ok()).unwrap_or(1.0);
        l.visible = n.attribute("visibility") != Some("hidden");
        if !group.is_empty() { l.group = Some(group.into_iter().rev().collect::<Vec<_>>().join("/")); }
        l.blend = match n.attribute("composite-op") {
            Some("svg:multiply") => Blend::Multiply,
            Some("svg:screen") => Blend::Screen,
            Some("svg:plus") => Blend::Add,
            _ => Blend::Normal,
        };
    }
    Ok(im)
}
