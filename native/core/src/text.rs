//! النص كأشكال: تشكيل الحروف (العربي يتصل صح) بـ rustybuzz، وكل حرف يتحول لخطوط مغلقة تنملي.
//! الخط الافتراضي Cairo (رخصة OFL) يدعم العربي والإنجليزي.

use rustybuzz::ttf_parser::{self, OutlineBuilder};

pub static CAIRO: &[u8] = include_bytes!("../../../app/src/main/res/font/cairo.ttf");

/// قطعة نص بنفس الشكل: الكلام، الحجم بالبكسل، واللون ARGB.
#[derive(Clone, Debug)]
pub struct Run { pub text: String, pub size: f32, pub color: u32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align { Left, Center, Right }

struct Pen { cur: Vec<(f32, f32)>, out: Vec<Vec<(f32, f32)>>, ox: f32, oy: f32, k: f32, last: (f32, f32) }
impl Pen {
    fn p(&self, x: f32, y: f32) -> (f32, f32) { (self.ox + x * self.k, self.oy - y * self.k) }
    fn flush(&mut self) { if self.cur.len() > 2 { self.out.push(std::mem::take(&mut self.cur)); } else { self.cur.clear(); } }
}
impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) { self.flush(); self.last = (x, y); let q = self.p(x, y); self.cur.push(q); }
    fn line_to(&mut self, x: f32, y: f32) { self.last = (x, y); let q = self.p(x, y); self.cur.push(q); }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        for i in 1..=6 { let t = i as f32 / 6.0; let u = 1.0 - t;
            let q = self.p(u * u * x0 + 2.0 * u * t * x1 + t * t * x, u * u * y0 + 2.0 * u * t * y1 + t * t * y); self.cur.push(q); }
        self.last = (x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x0, y0) = self.last;
        for i in 1..=8 { let t = i as f32 / 8.0; let u = 1.0 - t;
            let bx = u * u * u * x0 + 3.0 * u * u * t * x1 + 3.0 * u * t * t * x2 + t * t * t * x;
            let by = u * u * u * y0 + 3.0 * u * u * t * y1 + 3.0 * u * t * t * y2 + t * t * t * y;
            let q = self.p(bx, by); self.cur.push(q); }
        self.last = (x, y);
    }
    fn close(&mut self) { self.flush(); }
}

/// يرسم قطع النص بصندوق يبدي من (x, y) أعلى اليسار وعرضه width (0 = بلا لف للأسطر).
/// يرجع لكل حرف: خطوطه المغلقة (الثقوب مدموجة) ولونه.
pub fn layout(runs: &[Run], x: f32, y: f32, width: f32, align: Align, line_spacing: f32, font: Option<&[u8]>) -> Vec<(Vec<Vec<(f32, f32)>>, u32)> {
    let data = font.unwrap_or(CAIRO);
    let Some(face) = rustybuzz::Face::from_slice(data, 0) else { return vec![] };
    let upem = face.units_per_em() as f32;
    let (asc, desc) = (face.ascender() as f32 / upem, face.descender() as f32 / upem);
    // نقسم لأسطر: كل سطر قائمة (نص، حجم، لون)
    let mut lines: Vec<Vec<Run>> = vec![vec![]];
    for r in runs {
        for (i, part) in r.text.split(['\n', '\r']).enumerate() {
            if i > 0 { lines.push(vec![]); }
            if !part.is_empty() { lines.last_mut().unwrap().push(Run { text: part.to_string(), size: r.size, color: r.color }); }
        }
    }
    // لف الأسطر الطويلة بالكلمات
    let shape_dir = |r: &Run, rtl: Option<bool>| -> (Vec<(ttf_parser::GlyphId, f32, f32)>, f32) {
        let mut b = rustybuzz::UnicodeBuffer::new();
        b.push_str(&r.text);
        b.guess_segment_properties();
        if let Some(rtl) = rtl { b.set_direction(if rtl { rustybuzz::Direction::RightToLeft } else { rustybuzz::Direction::LeftToRight }); }
        let g = rustybuzz::shape(&face, &[], b);
        let k = r.size / upem;
        let mut pen = 0.0;
        let mut v = vec![];
        for (inf, pos) in g.glyph_infos().iter().zip(g.glyph_positions()) {
            v.push((ttf_parser::GlyphId(inf.glyph_id as u16), pen + pos.x_offset as f32 * k, pos.y_offset as f32 * k));
            pen += pos.x_advance as f32 * k;
        }
        (v, pen)
    };
    let shape = |r: &Run| shape_dir(r, None);
    let mut wrapped: Vec<Vec<Run>> = vec![];
    for ln in lines {
        if width <= 0.0 { wrapped.push(ln); continue; }
        let mut cur: Vec<Run> = vec![];
        let mut cw = 0.0;
        for r in ln {
            for (wi, w) in r.text.split_inclusive(' ').enumerate() {
                let piece = Run { text: w.to_string(), size: r.size, color: r.color };
                let pw = shape(&piece).1;
                if cw + pw > width && cw > 0.0 && (wi > 0 || !cur.is_empty()) { wrapped.push(std::mem::take(&mut cur)); cw = 0.0; }
                cw += pw;
                match cur.last_mut() { Some(l) if l.size == piece.size && l.color == piece.color => l.text.push_str(&piece.text), _ => cur.push(piece) }
            }
        }
        wrapped.push(cur);
    }
    let mut out = vec![];
    let mut base = y;
    for (li, ln) in wrapped.iter().enumerate() {
        let size = ln.iter().map(|r| r.size).fold(0.0f32, f32::max).max(runs.first().map(|r| r.size).unwrap_or(12.0));
        base += if li == 0 { size * asc } else { size * (asc - desc) + line_spacing };
        // اتجاهين بنفس السطر: نقسمه لقطع (عربي/لاتيني) وكل قطعة تتشكل باتجاهها،
        // والسطر الي يبدي بحرف عربي تنقلب ترتيب قطعه (مثل خوارزمية الاتجاه الثنائي المبسطة)
        let segs = bidi_segments(ln);
        let para_rtl = segs.iter().find_map(|(_, d)| *d).unwrap_or(false);
        let mut ordered: Vec<(Run, bool)> = segs.into_iter().map(|(r, d)| (r, d.unwrap_or(para_rtl))).collect();
        if para_rtl { ordered.reverse(); }
        let shaped: Vec<_> = ordered.iter().map(|(r, rtl)| (shape_dir(r, Some(*rtl)), r)).collect();
        let total: f32 = shaped.iter().map(|((_, w), _)| *w).sum();
        let mut pen = match align { Align::Left => x, Align::Center => x + (width - total) * 0.5, Align::Right => x + width - total };
        if width <= 0.0 && align != Align::Left { pen = x - if align == Align::Center { total * 0.5 } else { total }; }
        for ((glyphs, w), r) in shaped {
            let k = r.size / upem;
            for (gid, gx, gy) in glyphs {
                let mut p = Pen { cur: vec![], out: vec![], ox: pen + gx, oy: base - gy, k, last: (0.0, 0.0) };
                if face.outline_glyph(gid, &mut p).is_some() { p.flush(); if !p.out.is_empty() { out.push((p.out, r.color)); } }
            }
            pen += w;
        }
    }
    out
}

fn is_rtl(c: char) -> bool { matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) }
fn is_ltr(c: char) -> bool { c.is_alphanumeric() && !is_rtl(c) }

/// يقسم السطر لقطع باتجاه واحد. None = علامات بس (تاخذ اتجاه الفقرة).
fn bidi_segments(line: &[Run]) -> Vec<(Run, Option<bool>)> {
    let mut out: Vec<(Run, Option<bool>)> = vec![];
    for r in line {
        let mut cur = String::new();
        let mut dir: Option<bool> = None;
        for c in r.text.chars() {
            let d = if is_rtl(c) { Some(true) } else if is_ltr(c) { Some(false) } else { None };
            match (dir, d) {
                (Some(a), Some(b)) if a != b => {
                    // العلامات بالحافة (مسافة/نقطة) تبقى ويا القطعة الي قبلها
                    out.push((Run { text: std::mem::take(&mut cur), size: r.size, color: r.color }, dir));
                    dir = Some(b);
                }
                (None, Some(b)) => dir = Some(b),
                _ => {}
            }
            cur.push(c);
        }
        if !cur.is_empty() { out.push((Run { text: cur, size: r.size, color: r.color }, dir)); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latin_and_arabic_become_shapes() {
        let g = layout(&[Run { text: "Hi".into(), size: 40.0, color: 0xFF000000 }], 10.0, 10.0, 0.0, Align::Left, 0.0, None);
        assert_eq!(g.len(), 2, "حرفين");
        let ys: Vec<f32> = g.iter().flat_map(|(c, _)| c.iter().flatten().map(|p| p.1)).collect();
        assert!(ys.iter().all(|y| *y > 9.0 && *y < 70.0), "داخل السطر");
        // العربي يتشكل: «سلام» تطلع أقل من 4 أشكال منفصلة لو الحروف متصلة؟ نتأكد بس إنها مرسومة ومن اليمين لليسار
        let a = layout(&[Run { text: "ريشة".into(), size: 40.0, color: 0xFF000000 }], 0.0, 0.0, 300.0, Align::Right, 0.0, None);
        assert!(a.len() >= 3);
        let maxx = a.iter().flat_map(|(c, _)| c.iter().flatten().map(|p| p.0)).fold(f32::MIN, f32::max);
        assert!(maxx > 280.0 && maxx <= 301.0, "محاذاة يمين: {maxx}");
        // سطر مخلوط: الكلمة الإنجليزية ما تنقلب (H أول حرف من يسار القطعة اللاتينية)
        let m = layout(&[Run { text: "مرحبا Hi".into(), size: 40.0, color: 0xFF000000 }], 0.0, 0.0, 0.0, Align::Left, 0.0, None);
        let first = m.iter().map(|(c, _)| c.iter().flatten().map(|p| p.0).fold(f32::MAX, f32::min)).fold(f32::MAX, f32::min);
        let h_left = m[0].0.iter().flatten().map(|p| p.0).fold(f32::MAX, f32::min);
        assert!((h_left - first).abs() < 6.0, "اللاتيني يسار السطر بالفقرة العربية");
        // لف الأسطر
        let w = layout(&[Run { text: "one two three four five".into(), size: 20.0, color: 0xFF000000 }], 0.0, 0.0, 60.0, Align::Left, 0.0, None);
        let maxy = w.iter().flat_map(|(c, _)| c.iter().flatten().map(|p| p.1)).fold(f32::MIN, f32::max);
        assert!(maxy > 60.0, "انلف لأكثر من سطر: {maxy}");
    }
}
