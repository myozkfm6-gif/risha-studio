//! SVG (Inkscape، Illustrator، Blender Grease Pencil، OpenToonz، Moho وغيرها تصدّره):
//! كل مسار يبقى خطاً وتعبئة متجهية، وكل مجموعة عليا (طبقة Inkscape) تبقى طبقة.
use super::{argb, cubic, stroke, Imported};
use crate::model::*;
use usvg::tiny_skia_path::PathSegment;

fn paint_color(p: &usvg::Paint, op: f32, notes: &mut Vec<String>) -> Option<u32> {
    match p {
        usvg::Paint::Color(c) => Some(argb(c.red as f32 / 255.0, c.green as f32 / 255.0, c.blue as f32 / 255.0, op)),
        usvg::Paint::LinearGradient(g) => avg(g.stops(), op),
        usvg::Paint::RadialGradient(g) => avg(g.stops(), op),
        usvg::Paint::Pattern(_) => {
            note(notes, "نقشة (pattern) تحولت إلى رمادي");
            Some(argb(0.5, 0.5, 0.5, op))
        }
    }
}

/// تدرج التعبئة بكل ألوانه (لحد 8). الاتجاه من نقطتي التدرج بعد التحويلات.
fn paint_gradient(p: &usvg::Paint, op: f32, t: usvg::Transform) -> Option<(u32, Gradient)> {
    let stops_of = |st: &[usvg::Stop]| -> Vec<(f32, u32)> {
        st.iter().map(|s| (s.offset().get(), argb(s.color().red as f32 / 255.0, s.color().green as f32 / 255.0, s.color().blue as f32 / 255.0, s.opacity().get() * op))).collect()
    };
    match p {
        usvg::Paint::LinearGradient(g) if g.stops().len() >= 2 => {
            let m = t.pre_concat(g.transform());
            let (dx, dy) = (g.x2() - g.x1(), g.y2() - g.y1());
            let (vx, vy) = (m.sx * dx + m.kx * dy, m.ky * dx + m.sy * dy);
            Some(Gradient::from_stops(false, vy.atan2(vx).to_degrees(), &stops_of(g.stops())))
        }
        usvg::Paint::RadialGradient(g) if g.stops().len() >= 2 => Some(Gradient::from_stops(true, 0.0, &stops_of(g.stops()))),
        _ => None,
    }
}

fn avg(stops: &[usvg::Stop], op: f32) -> Option<u32> {
    if stops.is_empty() { return None; }
    let n = stops.len() as f32;
    let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
    for s in stops {
        r += s.color().red as f32 / 255.0; g += s.color().green as f32 / 255.0; b += s.color().blue as f32 / 255.0; a += s.opacity().get();
    }
    Some(argb(r / n, g / n, b / n, a / n * op))
}

fn note(notes: &mut Vec<String>, s: &str) {
    if !notes.iter().any(|n| n == s) { notes.push(s.into()); }
}

struct Ctx<'a> { im: &'a mut Imported, k: f32, layer: usize, count: usize }

fn walk(g: &usvg::Group, c: &mut Ctx, op: f32) {
    for n in g.children() {
        match n {
            usvg::Node::Group(gg) => walk(gg, c, op * gg.opacity().get()),
            usvg::Node::Path(p) => path(p, c, op),
            usvg::Node::Image(_) => note(&mut c.im.notes, "صورة نقطية داخل SVG ما انستوردت (الرسم المتجهي بس)"),
            usvg::Node::Text(_) => note(&mut c.im.notes, "النصوص داخل SVG ما انستوردت (حوّلها لمسارات قبل التصدير)"),
        }
    }
}

fn path(p: &usvg::Path, c: &mut Ctx, op: f32) {
    if !p.is_visible() { return; }
    let t = p.abs_transform();
    let k = c.k;
    let map = |x: f32, y: f32| { let mut pt = usvg::tiny_skia_path::Point::from_xy(x, y); t.map_point(&mut pt); (pt.x * k, pt.y * k) };
    let scale = ((t.sx * t.sx + t.ky * t.ky).sqrt() + (t.kx * t.kx + t.sy * t.sy).sqrt()) * 0.5 * k;
    let fill = p.fill().and_then(|f| paint_color(f.paint(), f.opacity().get() * op, &mut c.im.notes));
    let grad = p.fill().and_then(|f| paint_gradient(f.paint(), f.opacity().get() * op, t));
    let fill = grad.map(|g| g.0).or(fill);
    let (scol, sw) = match p.stroke() {
        Some(s) => {
            if !matches!(s.paint(), usvg::Paint::Color(_)) { note(&mut c.im.notes, "خط متدرج اللون تحول للونه المتوسط"); }
            (paint_color(s.paint(), s.opacity().get() * op, &mut c.im.notes), s.width().get() * scale)
        }
        None => (None, 0.0),
    };
    if fill.is_none() && scol.is_none() { return; }
    let mut subs: Vec<(Vec<(f32, f32)>, bool)> = vec![];
    let mut cur: Vec<(f32, f32)> = vec![];
    let mut last = (0.0, 0.0);
    let mut closed = false;
    for seg in p.data().segments() {
        match seg {
            PathSegment::MoveTo(q) => {
                if cur.len() > 1 { subs.push((std::mem::take(&mut cur), closed)); } else { cur.clear(); }
                closed = false;
                last = map(q.x, q.y); cur.push(last);
            }
            PathSegment::LineTo(q) => { last = map(q.x, q.y); cur.push(last); }
            PathSegment::QuadTo(a, q) => {
                let (a, q) = (map(a.x, a.y), map(q.x, q.y));
                let c1 = (last.0 + 2.0 / 3.0 * (a.0 - last.0), last.1 + 2.0 / 3.0 * (a.1 - last.1));
                let c2 = (q.0 + 2.0 / 3.0 * (a.0 - q.0), q.1 + 2.0 / 3.0 * (a.1 - q.1));
                cubic(&mut cur, last, c1, c2, q); last = q;
            }
            PathSegment::CubicTo(a, b, q) => { let q2 = map(q.x, q.y); cubic(&mut cur, last, map(a.x, a.y), map(b.x, b.y), q2); last = q2; }
            PathSegment::Close => closed = true,
        }
    }
    if cur.len() > 1 { subs.push((cur, closed)); }
    let li = c.layer;
    for (pts, closed) in subs {
        let id = c.im.doc.alloc();
        let st = stroke(id, &pts, scol.unwrap_or(fill.unwrap_or(0xFF000000)), if scol.is_some() { sw.max(0.3) } else { 0.0 },
                        if pts.len() >= 3 { fill } else { None }, closed || fill.is_some(), 1.0);
        let mut st = st;
        if st.fill.is_some() { st.gradient = grad.map(|g| g.1); }
        c.im.doc.layers[li].cells[0].strokes.push(st);
        c.count += 1;
    }
}

pub fn import(title: &str, bytes: &[u8]) -> Result<Imported, String> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| format!("SVG ما انقرى: {e}"))?;
    let size = tree.size();
    let (w, h) = (size.width().max(1.0), size.height().max(1.0));
    let k = (1920.0 / w.max(h)).min(4.0).max(0.05);
    let (sw, sh) = ((w * k).round() as u32, (h * k).round() as u32);
    let mut im = Imported::new("SVG", title, sw, sh, 24, 24);
    let root = tree.root();
    // كل مجموعة عليا = طبقة (طبقات Inkscape/Illustrator)، والمسارات المنفردة بطبقة «رسم».
    let mut groups: Vec<(String, &usvg::Group)> = vec![];
    let mut loose = false;
    for n in root.children() {
        match n {
            usvg::Node::Group(g) => groups.push((if g.id().is_empty() { format!("مجموعة {}", groups.len() + 1) } else { g.id().to_string() }, g)),
            _ => loose = true,
        }
    }
    let mut total = 0;
    if loose || groups.is_empty() {
        let id = im.doc.alloc();
        im.doc.layers.push(Layer::new_draw(id, "رسم"));
        let li = im.doc.layers.len() - 1;
        let mut c = Ctx { im: &mut im, k, layer: li, count: 0 };
        for n in root.children() {
            if let usvg::Node::Path(p) = n { path(p, &mut c, 1.0); }
        }
        total += c.count;
    }
    for (name, g) in groups {
        let id = im.doc.alloc();
        im.doc.layers.push(Layer::new_draw(id, &name));
        let li = im.doc.layers.len() - 1;
        let mut c = Ctx { im: &mut im, k, layer: li, count: 0 };
        walk(g, &mut c, g.opacity().get());
        total += c.count;
    }
    im.doc.layers.retain(|l| l.cells.iter().any(|c| !c.strokes.is_empty()));
    if total == 0 { return Err("SVG بدون مسارات مرسومة".into()); }
    im.notes.insert(0, format!("{total} مسار متجهي"));
    Ok(im)
}
