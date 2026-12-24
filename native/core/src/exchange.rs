//! التصدير لبرامج ثانية: نفس الرسمة الي تعرضها ريشة (قائمة الرسم لكل إطار) تنكتب بلغة البرنامج.
//! - أدوبي: SVG لكل إطار (Illustrator / Animate) + Lottie (After Effects عبر Bodymovin).
//! - بلندر: سكربت بايثون يبني Grease Pencil بكل الإطارات (Blender 4.3 وأحدث).
//! - موهو: ملف .moho بطبقة تبديل، كل إطار مجموعة أشكال فكتور.
//! كلها «مخبوزة»: الشكل النهائي لكل إطار ينكتب كما هو، فالحركة تطلع مطابقة لريشة،
//! بس العظام والعصي ما تنتقل كعظام قابلة للتحريك بالبرنامج الثاني (التقرير يكول هذا بصراحة).
use crate::model::Document;
use crate::raster::{self, Rgba};
use crate::render::{self, ITEM_FX, ITEM_GRAD, ITEM_IMAGE, ITEM_LAYER, ITEM_MASK, ITEM_MESH, ITEM_POLY, ITEM_SHADE, ITEM_STOPS, ITEM_TEX};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;

/// تدرّج لون: (دائري؟، اللون الثاني ARGB، x0, y0, x1, y1، ألوان وسطية (موضع، ARGB)).
#[derive(Clone, Debug)]
pub struct Grad { pub radial: bool, pub c2: u32, pub p: [f32; 4], pub stops: Vec<(f32, u32)> }

#[derive(Clone, Debug)]
pub enum Item {
    /// مضلع معبّى: لون ARGB، شفافية إضافية، النقاط بإحداثيات المشهد.
    Poly { color: u32, alpha: f32, pts: Vec<(f32, f32)>, grad: Option<Grad> },
    /// صورة: الأصل، المنطقة منه، والمصفوفة من بكسل المنطقة للمشهد.
    Image { asset: u64, region: [f32; 4], m: [f32; 6] },
    /// صورة بشبكة: مثلثات (uv بالمنطقة، ونقاطها بالمشهد).
    Mesh { asset: u64, region: [f32; 4], tris: Vec<([(f32, f32); 3], [(f32, f32); 3])> },
}

#[derive(Clone, Debug)]
pub struct VLayer { pub index: usize, pub name: String, pub opacity: f32, pub blend: u8, pub masks: Vec<(bool, Vec<Vec<(f32, f32)>>)>, pub fx: bool, pub items: Vec<Item> }

/// تقرير صريح بالي ما انتقل.
#[derive(Default, Debug, Clone)]
pub struct Notes { pub images: bool, pub masks: bool, pub fx: bool, pub blend: bool, pub gradients: bool }

impl Notes {
    pub fn lines(&self, target: &str) -> Vec<String> {
        let mut v = vec![format!("الحركة مخبوزة: كل إطار ينكتب بشكله النهائي، فالحركة تطلع مطابقة لريشة، بس العظام وعصي التحكم ما تصير عظام قابلة للتحريك داخل {target}.")];
        if self.images { v.push(format!("الصور الملصقة (مو فكتور) ما تنتقل لـ{target}.")); }
        if self.masks { v.push(format!("الأقنعة ما تنتقل لـ{target}: الأجزاء المقصوصة تبين كاملة.")); }
        if self.fx { v.push("مؤثرات الطبقات (ضبابية، توهج...) ما تنتقل.".into()); }
        if self.blend { v.push(format!("أوضاع الدمج (ضرب، شاشة...) تصير عادية بـ{target}.")); }
        if self.gradients { v.push(format!("التدرجات تصير لون واحد بـ{target}.")); }
        v
    }
}

fn c32(hi: f32, lo: f32) -> u32 { ((hi as u32) << 16) | (lo as u32 & 0xFFFF) }

/// يفك قائمة الرسم لإطار إلى طبقات وعناصر (نفس الي يرسمه الراسم بالضبط).
pub fn frame(doc: &Document, f: f32) -> Vec<VLayer> {
    let list = render::draw_list(doc, f, None);
    let n = list.first().copied().unwrap_or(0.0) as usize;
    let mut out: Vec<VLayer> = vec![];
    let (mut i, mut grad, mut stops): (usize, Option<[f32; 7]>, Vec<(f32, u32)>) = (1, None, vec![]);
    for _ in 0..n {
        if i >= list.len() { break; }
        let k = list[i];
        if k == ITEM_LAYER {
            let li = list[i + 1] as usize;
            let name = doc.layers.get(li).map(|l| l.name.clone()).unwrap_or_else(|| "جسيمات".into());
            out.push(VLayer { index: li, name, opacity: list[i + 2], blend: list[i + 3] as u8, masks: vec![], fx: false, items: vec![] });
            i += 4;
        } else if k == ITEM_SHADE { i += 7; }
        else if k == ITEM_TEX { i += 2; }
        else if k == ITEM_STOPS {
            let m = list[i + 1] as usize;
            stops = (0..m).map(|j| (list[i + 2 + j * 3], c32(list[i + 3 + j * 3], list[i + 4 + j * 3]))).collect();
            i += 2 + m * 3;
        } else if k == ITEM_GRAD {
            grad = Some([list[i + 1], list[i + 2], list[i + 3], list[i + 4], list[i + 5], list[i + 6], list[i + 7]]);
            i += 8;
        } else if k == ITEM_POLY {
            let cnt = list[i + 7] as usize;
            let pts: Vec<(f32, f32)> = (0..cnt).map(|j| (list[i + 8 + j * 2], list[i + 9 + j * 2])).collect();
            let g = grad.take().map(|g| Grad { radial: g[0] > 0.5, c2: c32(g[1], g[2]), p: [g[3], g[4], g[5], g[6]], stops: std::mem::take(&mut stops) });
            stops.clear();
            if let Some(l) = out.last_mut() { l.items.push(Item::Poly { color: c32(list[i + 3], list[i + 4]), alpha: list[i + 5], pts, grad: g }); }
            i += 8 + cnt * 2;
        } else if k == ITEM_FX {
            let m = list[i + 1] as usize;
            if let Some(l) = out.last_mut() { l.fx = true; }
            i += 2 + m * 7;
        } else if k == ITEM_MASK {
            let inv = list[i + 2] > 0.5;
            let np = list[i + 3] as usize;
            let mut j = i + 4; let mut polys = vec![];
            for _ in 0..np {
                let cnt = list[j] as usize;
                polys.push((0..cnt).map(|q| (list[j + 1 + q * 2], list[j + 2 + q * 2])).collect());
                j += 1 + cnt * 2;
            }
            if let Some(l) = out.last_mut() { l.masks.push((inv, polys)); }
            i = j;
        } else if k == ITEM_MESH {
            let asset = list[i + 2] as u64;
            let r = [list[i + 5], list[i + 6], list[i + 7], list[i + 8]];
            let (cols, rows) = (list[i + 9] as usize, list[i + 10] as usize);
            let nv = (cols + 1) * (rows + 1);
            let v: Vec<(f32, f32)> = (0..nv).map(|q| (list[i + 11 + q * 2], list[i + 12 + q * 2])).collect();
            let uv = |c: usize, rw: usize| (r[2] * c as f32 / cols.max(1) as f32, r[3] * rw as f32 / rows.max(1) as f32);
            let mut tris = vec![];
            for rw in 0..rows { for c in 0..cols {
                let (a0, a1, a2, a3) = (rw * (cols + 1) + c, rw * (cols + 1) + c + 1, (rw + 1) * (cols + 1) + c, (rw + 1) * (cols + 1) + c + 1);
                tris.push(([uv(c, rw), uv(c + 1, rw), uv(c, rw + 1)], [v[a0], v[a1], v[a2]]));
                tris.push(([uv(c + 1, rw), uv(c + 1, rw + 1), uv(c, rw + 1)], [v[a1], v[a3], v[a2]]));
            } }
            if let Some(l) = out.last_mut() { l.items.push(Item::Mesh { asset, region: r, tris }); }
            i += 11 + nv * 2;
        } else if k == ITEM_IMAGE {
            let mut m = [0.0f32; 6];
            m.copy_from_slice(&list[i + 9..i + 15]);
            if let Some(l) = out.last_mut() { l.items.push(Item::Image { asset: list[i + 2] as u64, region: [list[i + 5], list[i + 6], list[i + 7], list[i + 8]], m }); }
            i += 15;
        } else { break; }
    }
    out
}

/// تبسيط دوغلاس-بوكر لمضلع مغلق.
pub fn simplify(p: &[(f32, f32)], tol: f32) -> Vec<(f32, f32)> {
    if p.len() <= 4 { return p.to_vec(); }
    fn dp(p: &[(f32, f32)], a: usize, b: usize, tol: f32, keep: &mut Vec<bool>) {
        let mut stack = vec![(a, b)];
        while let Some((a, b)) = stack.pop() {
            if b <= a + 1 { continue; }
            let (ax, ay) = p[a]; let (bx, by) = p[b];
            let (dx, dy) = (bx - ax, by - ay); let l = dx.hypot(dy);
            let (mut best, mut bi) = (0.0f32, 0usize);
            for i in a + 1..b {
                let (x, y) = p[i];
                let d = if l < 1e-6 { (x - ax).hypot(y - ay) } else { ((x - ax) * dy - (y - ay) * dx).abs() / l };
                if d > best { best = d; bi = i; }
            }
            if best > tol { keep[bi] = true; stack.push((a, bi)); stack.push((bi, b)); }
        }
    }
    // نقسم المضلع عند أبعد نقطتين حتى يشتغل على المغلق
    let far = (1..p.len()).max_by(|&i, &j| { let di = (p[i].0 - p[0].0).hypot(p[i].1 - p[0].1); let dj = (p[j].0 - p[0].0).hypot(p[j].1 - p[0].1); di.partial_cmp(&dj).unwrap_or(std::cmp::Ordering::Equal) }).unwrap_or(1);
    let mut q: Vec<(f32, f32)> = p.to_vec(); q.push(p[0]);
    let mut keep = vec![false; q.len()];
    keep[0] = true; keep[far] = true; keep[q.len() - 1] = true;
    dp(&q, 0, far, tol, &mut keep);
    dp(&q, far, q.len() - 1, tol, &mut keep);
    let out: Vec<(f32, f32)> = q[..q.len() - 1].iter().zip(&keep).filter(|(_, k)| **k).map(|(p, _)| *p).collect();
    if out.len() < 3 { p.to_vec() } else { out }
}

/// يقسم مضلع (بقاعدة nonzero) لقطع بدون ثقوب: Grease Pencil ما يعرف الثقوب، فالحلقة (مثل إطار خط مغلق)
/// تنقص بخط عمودي يمر بنص الثقب لحد ما تخلص الثقوب.
pub fn hole_free(p: &[(f32, f32)]) -> Vec<Vec<(f32, f32)>> {
    use i_overlay::core::fill_rule::FillRule;
    use i_overlay::core::overlay_rule::OverlayRule;
    use i_overlay::float::simplify::SimplifyShape;
    use i_overlay::float::single::SingleFloatOverlay;
    let path: Vec<[f64; 2]> = p.iter().map(|(x, y)| [*x as f64, *y as f64]).collect();
    let mut queue: Vec<(Vec<Vec<[f64; 2]>>, u32)> = path.simplify_shape(FillRule::NonZero).into_iter().map(|s| (s, 0)).collect();
    let mut out = vec![];
    while let Some((shape, depth)) = queue.pop() {
        if shape.is_empty() || shape[0].len() < 3 { continue; }
        if shape.len() == 1 || depth > 10 {
            out.push(shape[0].iter().map(|q| (q[0] as f32, q[1] as f32)).collect());
            continue;
        }
        let h = &shape[1];
        let cx = h.iter().map(|q| q[0]).sum::<f64>() / h.len() as f64;
        let (mut y0, mut y1, mut x0, mut x1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for q in &shape[0] { y0 = y0.min(q[1]); y1 = y1.max(q[1]); x0 = x0.min(q[0]); x1 = x1.max(q[0]); }
        for (a, b) in [(x0 - 1.0, cx), (cx, x1 + 1.0)] {
            let rect = vec![[a, y0 - 1.0], [b, y0 - 1.0], [b, y1 + 1.0], [a, y1 + 1.0]];
            for piece in shape.overlay(&rect, OverlayRule::Intersect, FillRule::NonZero) { queue.push((piece, depth + 1)); }
        }
    }
    out
}

fn rgb(c: u32) -> (u8, u8, u8) { ((c >> 16) as u8, (c >> 8) as u8, c as u8) }
fn alpha(c: u32) -> f32 { ((c >> 24) & 0xFF) as f32 / 255.0 }
fn hex(c: u32) -> String { let (r, g, b) = rgb(c); format!("#{r:02x}{g:02x}{b:02x}") }

fn b64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len() * 4 / 3 + 4);
    for ch in data.chunks(3) {
        let b = [ch[0], *ch.get(1).unwrap_or(&0), *ch.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for k in 0..4 {
            if k <= ch.len() { s.push(T[((n >> (18 - 6 * k)) & 63) as usize] as char); } else { s.push('='); }
        }
    }
    s
}

/// قص منطقة من صورة وترميزها PNG (للـSVG).
fn crop_png(img: &Rgba, r: [f32; 4]) -> Vec<u8> {
    let (x0, y0) = (r[0].max(0.0) as u32, r[1].max(0.0) as u32);
    let w = (r[2].max(1.0) as u32).min(img.w.saturating_sub(x0)).max(1);
    let h = (r[3].max(1.0) as u32).min(img.h.saturating_sub(y0)).max(1);
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y0 + h { for x in x0..x0 + w {
        let k = ((y.min(img.h - 1) * img.w + x.min(img.w - 1)) * 4) as usize;
        px.extend_from_slice(&img.px[k..k + 4]);
    } }
    raster::encode_png(&Rgba { w, h, px })
}

const BLENDS: [&str; 11] = ["normal", "multiply", "screen", "plus-lighter", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light", "soft-light"];

fn path_d(pts: &[(f32, f32)]) -> String {
    let mut d = String::new();
    for (k, (x, y)) in pts.iter().enumerate() { let _ = write!(d, "{}{:.2} {:.2}", if k == 0 { "M" } else { "L" }, x, y); }
    d.push('Z');
    d
}

/// إطار واحد كملف SVG (يفتحه Illustrator و Animate وإنكسكيب والمتصفح).
pub fn svg(doc: &Document, assets: &HashMap<u64, Rgba>, f: f32, background: bool) -> String {
    let (w, h) = (doc.width, doc.height);
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">\n");
    if background { let _ = writeln!(s, "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", hex(doc.background)); }
    let mut defs = String::new();
    let mut body = String::new();
    let mut uid = 0usize;
    let mut img_ids: HashMap<(u64, [i32; 4]), String> = HashMap::new();
    for l in frame(doc, f) {
        let mut attrs = format!(" id=\"{}\"", xml(&format!("L{}_{}", l.index, l.name)));
        if l.opacity < 0.999 { let _ = write!(attrs, " opacity=\"{:.3}\"", l.opacity); }
        if l.blend > 0 { let _ = write!(attrs, " style=\"mix-blend-mode:{}\"", BLENDS.get(l.blend as usize).unwrap_or(&"normal")); }
        let mut open = format!("<g{attrs}>\n");
        let mut close = String::from("</g>\n");
        for (inv, polys) in &l.masks {
            uid += 1;
            let d: String = polys.iter().map(|p| path_d(p)).collect();
            if *inv {
                let _ = writeln!(defs, "<mask id=\"m{uid}\"><rect x=\"-1e5\" y=\"-1e5\" width=\"2e5\" height=\"2e5\" fill=\"white\"/><path d=\"{d}\" fill=\"black\"/></mask>");
                open = format!("{open}<g mask=\"url(#m{uid})\">\n");
            } else {
                let _ = writeln!(defs, "<clipPath id=\"m{uid}\"><path d=\"{d}\"/></clipPath>");
                open = format!("{open}<g clip-path=\"url(#m{uid})\">\n");
            }
            close.insert_str(0, "</g>\n");
        }
        body.push_str(&open);
        for it in &l.items {
            match it {
                Item::Poly { color, alpha: a, pts, grad } => {
                    if pts.len() < 3 { continue; }
                    let op = alpha(*color) * a;
                    let fill = if let Some(g) = grad {
                        uid += 1;
                        let mut st = format!("<stop offset=\"0\" stop-color=\"{}\" stop-opacity=\"{:.3}\"/>", hex(*color), op);
                        for (p, c) in &g.stops { let _ = write!(st, "<stop offset=\"{:.3}\" stop-color=\"{}\" stop-opacity=\"{:.3}\"/>", p, hex(*c), alpha(*c) * a); }
                        let _ = write!(st, "<stop offset=\"1\" stop-color=\"{}\" stop-opacity=\"{:.3}\"/>", hex(g.c2), alpha(g.c2) * a);
                        if g.radial {
                            let r = (g.p[2] - g.p[0]).hypot(g.p[3] - g.p[1]);
                            let _ = writeln!(defs, "<radialGradient id=\"g{uid}\" gradientUnits=\"userSpaceOnUse\" cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\">{st}</radialGradient>", g.p[0], g.p[1], r);
                        } else {
                            let _ = writeln!(defs, "<linearGradient id=\"g{uid}\" gradientUnits=\"userSpaceOnUse\" x1=\"{:.2}\" y1=\"{:.2}\" x2=\"{:.2}\" y2=\"{:.2}\">{st}</linearGradient>", g.p[0], g.p[1], g.p[2], g.p[3]);
                        }
                        format!("fill=\"url(#g{uid})\"")
                    } else { format!("fill=\"{}\" fill-opacity=\"{:.3}\"", hex(*color), op) };
                    let _ = writeln!(body, "<path d=\"{}\" {fill}/>", path_d(pts));
                }
                Item::Image { asset, region, m } => {
                    let Some(img) = assets.get(asset) else { continue };
                    let key = (*asset, region.map(|v| v as i32));
                    let id = img_ids.entry(key).or_insert_with(|| {
                        let id = format!("i{}", img_ids_len(&uid));
                        let _ = writeln!(defs, "<image id=\"{id}\" width=\"{}\" height=\"{}\" xlink:href=\"data:image/png;base64,{}\"/>", region[2], region[3], b64(&crop_png(img, *region)));
                        id
                    }).clone();
                    uid += 1;
                    let _ = writeln!(body, "<use xlink:href=\"#{id}\" transform=\"matrix({:.5} {:.5} {:.5} {:.5} {:.2} {:.2})\"/>", m[0], m[1], m[2], m[3], m[4], m[5]);
                }
                Item::Mesh { asset, region, tris } => {
                    let Some(img) = assets.get(asset) else { continue };
                    let key = (*asset, region.map(|v| v as i32));
                    let id = img_ids.entry(key).or_insert_with(|| {
                        let id = format!("i{}", img_ids_len(&uid));
                        let _ = writeln!(defs, "<image id=\"{id}\" width=\"{}\" height=\"{}\" xlink:href=\"data:image/png;base64,{}\"/>", region[2], region[3], b64(&crop_png(img, *region)));
                        id
                    }).clone();
                    for (uv, xy) in tris {
                        let Some(m) = tri_affine(uv, xy) else { continue };
                        uid += 1;
                        // المثلث يتوسّع شوية حتى ما تبين خطوط بين المثلثات
                        let (cx, cy) = ((uv[0].0 + uv[1].0 + uv[2].0) / 3.0, (uv[0].1 + uv[1].1 + uv[2].1) / 3.0);
                        let grow = |p: (f32, f32)| { let (dx, dy) = (p.0 - cx, p.1 - cy); let l = dx.hypot(dy).max(1e-3); (p.0 + dx / l * 0.6, p.1 + dy / l * 0.6) };
                        let t: Vec<(f32, f32)> = uv.iter().map(|p| grow(*p)).collect();
                        let _ = writeln!(defs, "<clipPath id=\"t{uid}\"><path d=\"{}\"/></clipPath>", path_d(&t));
                        let _ = writeln!(body, "<g transform=\"matrix({:.5} {:.5} {:.5} {:.5} {:.2} {:.2})\"><use xlink:href=\"#{id}\" clip-path=\"url(#t{uid})\"/></g>", m[0], m[1], m[2], m[3], m[4], m[5]);
                    }
                }
            }
        }
        body.push_str(&close);
    }
    if !defs.is_empty() { let _ = writeln!(s, "<defs>\n{defs}</defs>"); }
    s.push_str(&body);
    s.push_str("</svg>\n");
    s
}

fn img_ids_len(uid: &usize) -> usize { *uid + 1_000_000 }

/// تحويل خطي يودّي مثلث uv لمثلث المشهد.
fn tri_affine(uv: &[(f32, f32); 3], xy: &[(f32, f32); 3]) -> Option<[f32; 6]> {
    let (u0, v0) = uv[0]; let (u1, v1) = uv[1]; let (u2, v2) = uv[2];
    let det = (u1 - u0) * (v2 - v0) - (u2 - u0) * (v1 - v0);
    if det.abs() < 1e-9 { return None; }
    let (x0, y0) = xy[0]; let (x1, y1) = xy[1]; let (x2, y2) = xy[2];
    let a = ((x1 - x0) * (v2 - v0) - (x2 - x0) * (v1 - v0)) / det;
    let c = ((x2 - x0) * (u1 - u0) - (x1 - x0) * (u2 - u0)) / det;
    let b = ((y1 - y0) * (v2 - v0) - (y2 - y0) * (v1 - v0)) / det;
    let d = ((y2 - y0) * (u1 - u0) - (y1 - y0) * (u2 - u0)) / det;
    Some([a, b, c, d, x0 - a * u0 - c * v0, y0 - b * u0 - d * v0])
}

fn xml(s: &str) -> String { s.chars().map(|c| match c { '<' => "_".into(), '>' => "_".into(), '&' => "_".into(), '"' => "_".into(), ' ' => "_".into(), c => c.to_string() }).collect() }

fn notes_of(frames: &[Vec<VLayer>], target: Target) -> Notes {
    let mut n = Notes::default();
    for f in frames { for l in f {
        if l.fx { n.fx = true; }
        if !l.masks.is_empty() && target != Target::Adobe { n.masks = true; }
        if l.blend > 0 && target != Target::Adobe { n.blend = true; }
        for it in &l.items { match it {
            Item::Image { .. } | Item::Mesh { .. } => if target != Target::Adobe { n.images = true; },
            Item::Poly { grad: Some(_), .. } => if target == Target::Blender || target == Target::Moho { n.gradients = true; },
            _ => {}
        } }
    } }
    n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target { Adobe, Blender, Moho, MohoRig }

impl Target {
    pub fn parse(s: &str) -> Option<Target> {
        match s { "adobe" => Some(Target::Adobe), "blender" => Some(Target::Blender), "moho" => Some(Target::Moho), "moho_rig" => Some(Target::MohoRig), _ => None }
    }
    pub fn name(&self) -> &'static str { match self { Target::Adobe => "أدوبي", Target::Blender => "بلندر", Target::Moho | Target::MohoRig => "موهو" } }
}

/// النتيجة: الملف (بايتات) + اسم امتداده + ملاحظات صريحة بالي ما انتقل.
pub struct Exported { pub bytes: Vec<u8>, pub ext: &'static str, pub notes: Vec<String>, pub frames: u32 }

pub fn export(doc: &Document, raw_assets: &HashMap<u64, Vec<u8>>, target: Target, mut progress: impl FnMut(f32)) -> Result<Exported, String> {
    if target == Target::MohoRig { let r = crate::import::moho_back::export(doc, raw_assets); progress(1.0); return r; }
    let n = doc.frames.max(1);
    let mut frames = Vec::with_capacity(n as usize);
    for f in 0..n {
        let mut fl = frame(doc, f as f32);
        // تبسيط النقاط الزايدة (فرق أقل من ثلث بكسل ما يبين): يصغّر الملف كلش بدون تغيير بالشكل
        if target != Target::Moho { for l in fl.iter_mut() { for it in l.items.iter_mut() { if let Item::Poly { pts, .. } = it { *pts = simplify(pts, 0.35); } } } }
        frames.push(fl);
        progress(0.6 * (f + 1) as f32 / n as f32);
    }
    let notes = notes_of(&frames, target).lines(target.name());
    let out = match target {
        Target::Adobe => {
            let assets = raster::decode_assets(raw_assets);
            let mut z = Zipper::new();
            for f in 0..n {
                z.add(&format!("svg/frame_{:05}.svg", f + 1), svg(doc, &assets, f as f32, true).as_bytes())?;
                progress(0.6 + 0.3 * (f + 1) as f32 / n as f32);
            }
            z.add("animation_lottie.json", serde_json::to_string(&lottie(doc, &frames)).map_err(|e| e.to_string())?.as_bytes())?;
            let mut readme = String::from("ملف ريشة للبرامج الي تقرا لغة أدوبي:\n- مجلد svg: كل إطار صورة فكتور SVG مرقّمة. Illustrator يفتحها، وAnimate يستوردها (File > Import to Stage).\n- animation_lottie.json: الحركة كاملة بصيغة Lottie (Bodymovin)، تفتح بـAfter Effects عبر إضافة Bodymovin/LottieFiles وبأي مشغل لوتي.\n\n");
            for l in &notes { readme.push_str("- "); readme.push_str(l); readme.push('\n'); }
            z.add("اقرأني.txt", readme.as_bytes())?;
            Exported { bytes: z.finish()?, ext: "zip", notes: notes.clone(), frames: n }
        }
        Target::MohoRig => unreachable!("رجعنا فوگ"),
        Target::Blender => Exported { bytes: blender_py(doc, &frames)?.into_bytes(), ext: "py", notes: notes.clone(), frames: n },
        Target::Moho => {
            let p = moho_project(doc, &frames);
            drop(frames);
            let mut z = Zipper::new();
            z.add("Project.mohoproj", p.as_bytes())?;
            Exported { bytes: z.finish()?, ext: "moho", notes: notes.clone(), frames: n }
        }
    };
    progress(1.0);
    Ok(out)
}

struct Zipper { w: zip::ZipWriter<std::io::Cursor<Vec<u8>>> }
impl Zipper {
    fn new() -> Self { Zipper { w: zip::ZipWriter::new(std::io::Cursor::new(vec![])) } }
    fn add(&mut self, name: &str, data: &[u8]) -> Result<(), String> {
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        self.w.start_file(name, o).map_err(|e| e.to_string())?;
        self.w.write_all(data).map_err(|e| e.to_string())
    }
    fn finish(self) -> Result<Vec<u8>, String> { Ok(self.w.finish().map_err(|e| e.to_string())?.into_inner()) }
}

fn col01(c: u32) -> [f64; 3] { let (r, g, b) = rgb(c); [r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0] }
fn r2(v: f32) -> f64 { (v as f64 * 100.0).round() / 100.0 }

fn lottie_path(pts: &[(f32, f32)]) -> Value {
    let v: Vec<Value> = pts.iter().map(|(x, y)| json!([r2(*x), r2(*y)])).collect();
    let z: Vec<Value> = pts.iter().map(|_| json!([0, 0])).collect();
    json!({"c": true, "v": v, "i": z.clone(), "o": z})
}

/// Lottie مخبوز: كل إطار طبقات أشكال ظاهرة لإطار واحد بس.
pub fn lottie(doc: &Document, frames: &[Vec<VLayer>]) -> Value {
    let mut layers = vec![];
    let mut ind = 1;
    for (f, fl) in frames.iter().enumerate() {
        // لوتي: أول طبقة بالقائمة هي الفوق، فنقلب الترتيب
        for l in fl.iter().rev() {
            let mut shapes = vec![];
            for it in l.items.iter().rev() {
                let Item::Poly { color, alpha: a, pts, grad } = it else { continue };
                if pts.len() < 3 { continue; }
                let op = (alpha(*color) * a * 100.0).round() as f64;
                let fill = if let Some(g) = grad {
                    let mut st: Vec<(f32, u32)> = vec![(0.0, *color)];
                    st.extend(g.stops.iter().cloned());
                    st.push((1.0, g.c2));
                    let mut k: Vec<f64> = vec![];
                    for (p, c) in &st { let cc = col01(*c); k.extend([*p as f64, cc[0], cc[1], cc[2]]); }
                    for (p, c) in &st { k.extend([*p as f64, (alpha(*c) * a) as f64]); }
                    json!({"ty":"gf","nm":"تدرج","o":{"a":0,"k":100},"r":1,"t": if g.radial {2} else {1},
                        "s":{"a":0,"k":[r2(g.p[0]), r2(g.p[1])]},"e":{"a":0,"k":[r2(g.p[2]), r2(g.p[3])]},
                        "g":{"p": st.len(),"k":{"a":0,"k":k}},"h":{"a":0,"k":0},"a":{"a":0,"k":0}})
                } else {
                    let c = col01(*color);
                    json!({"ty":"fl","nm":"تعبئة","o":{"a":0,"k":op},"c":{"a":0,"k":[c[0], c[1], c[2], 1]},"r":1})
                };
                shapes.push(json!({"ty":"gr","nm":"شكل","it":[
                    {"ty":"sh","nm":"مسار","ks":{"a":0,"k":lottie_path(pts)}}, fill,
                    {"ty":"tr","p":{"a":0,"k":[0,0]},"a":{"a":0,"k":[0,0]},"s":{"a":0,"k":[100,100]},"r":{"a":0,"k":0},"o":{"a":0,"k":100}}]}));
            }
            if shapes.is_empty() { continue; }
            let mut masks = vec![];
            for (mi, (inv, polys)) in l.masks.iter().enumerate() {
                for (pi, p) in polys.iter().enumerate() {
                    // أول قناع جمع، والأقنعة الي بعده تقاطع ويا الي قبلها
                    let mode = if mi == 0 { "a" } else if pi == 0 { "i" } else { "a" };
                    masks.push(json!({"inv": inv, "mode": mode, "pt":{"a":0,"k":lottie_path(p)}, "o":{"a":0,"k":100}, "x":{"a":0,"k":0}}));
                }
            }
            let mut layer = json!({"ddd":0,"ind":ind,"ty":4,"nm":format!("{} إطار {}", l.name, f + 1),"sr":1,
                "ks":{"o":{"a":0,"k":(l.opacity * 100.0).round()},"r":{"a":0,"k":0},"p":{"a":0,"k":[0,0,0]},"a":{"a":0,"k":[0,0,0]},"s":{"a":0,"k":[100,100,100]}},
                "ao":0,"shapes":shapes,"ip":f,"op":f + 1,"st":0,"bm":if (l.blend as usize) < 12 { l.blend } else { 0 }});
            if !masks.is_empty() { layer["hasMask"] = json!(true); layer["masksProperties"] = json!(masks); }
            layers.push(layer);
            ind += 1;
        }
    }
    let bg = col01(doc.background);
    layers.push(json!({"ddd":0,"ind":ind,"ty":1,"nm":"الخلفية","sc":hex(doc.background),"sw":doc.width,"sh":doc.height,
        "ks":{"o":{"a":0,"k":(alpha(doc.background) * 100.0).round()},"r":{"a":0,"k":0},"p":{"a":0,"k":[0,0,0]},"a":{"a":0,"k":[0,0,0]},"s":{"a":0,"k":[100,100,100]}},
        "ao":0,"ip":0,"op":frames.len(),"st":0,"bm":0}));
    let _ = bg;
    json!({"v":"5.7.4","fr":doc.fps.max(1),"ip":0,"op":frames.len(),"w":doc.width,"h":doc.height,"nm":"ريشة","ddd":0,"assets":[],"layers":layers,"meta":{"g":"Risha Studio"}})
}

/// سكربت بلندر: يبني كائن Grease Pencil بطبقات ريشة وكل الإطارات، وكاميرا بحجم المشهد.
pub fn blender_py(doc: &Document, frames: &[Vec<VLayer>]) -> Result<String, String> {
    // البيانات: الألوان (مواد) + لكل طبقة: اسمها، شفافيتها، ولكل إطار المضلعات (رقم المادة + نقاط بالمتر)
    let mut mats: Vec<[f64; 4]> = vec![];
    let mut mat_ix: HashMap<(u32, u32), usize> = HashMap::new();
    let mut order: Vec<String> = vec![];
    let mut layers: HashMap<String, (f32, Vec<(usize, Vec<(usize, Vec<f64>)>)>)> = HashMap::new();
    let (w, h) = (doc.width as f32, doc.height as f32);
    for (f, fl) in frames.iter().enumerate() {
        for l in fl {
            let key = format!("{:03} {}", l.index, l.name);
            if !layers.contains_key(&key) { order.push(key.clone()); }
            let e = layers.entry(key).or_insert((l.opacity, vec![]));
            let mut polys = vec![];
            for it in &l.items {
                let Item::Poly { color, alpha: a, pts, .. } = it else { continue };
                if pts.len() < 3 { continue; }
                let al = alpha(*color) * a;
                for pts in hole_free(pts) {
                let k = (*color & 0xFFFFFF, (al * 255.0).round() as u32);
                let mi = *mat_ix.entry(k).or_insert_with(|| { let c = col01(*color); mats.push([c[0], c[1], c[2], al as f64]); mats.len() - 1 });
                let mut xs = Vec::with_capacity(pts.len() * 2);
                for (x, y) in pts { xs.push(((x - w / 2.0) / 100.0 * 1000.0).round() as f64 / 1000.0); xs.push(((h / 2.0 - y) / 100.0 * 1000.0).round() as f64 / 1000.0); }
                polys.push((mi, xs));
                }
            }
            e.1.push((f, polys));
        }
    }
    let ls: Vec<Value> = order.iter().map(|k| { let (op, fr) = &layers[k]; json!({"name": k, "opacity": op, "frames": fr.iter().map(|(f, p)| json!([f, p.iter().map(|(m, xs)| json!([m, xs])).collect::<Vec<_>>()])).collect::<Vec<_>>()}) }).collect();
    let data = json!({"w": doc.width, "h": doc.height, "fps": doc.fps.max(1), "frames": frames.len(), "bg": col01(doc.background), "mats": mats, "layers": ls});
    let raw = serde_json::to_vec(&data).map_err(|e| e.to_string())?;
    let mut enc = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    enc.write_all(&raw).map_err(|e| e.to_string())?;
    let packed = b64(&enc.finish().map_err(|e| e.to_string())?);
    let mut lines = String::new();
    for ch in packed.as_bytes().chunks(100) { lines.push_str(std::str::from_utf8(ch).unwrap()); lines.push('\n'); }
    Ok(format!(r#"# ملف من ريشة ستوديو: افتح Blender 4.3 أو أحدث > تبويب Scripting > Open هذا الملف > Run Script
# Risha Studio export: open in Blender 4.3+ (Scripting tab > Open > Run Script).
# يبني كائن Grease Pencil بكل طبقات وإطارات الحركة، وكاميرا بحجم المشهد.
import bpy, json, zlib, base64

DATA = """
{lines}"""

def build():
    d = json.loads(zlib.decompress(base64.b64decode("".join(DATA.split()))))
    sc = bpy.context.scene
    sc.render.fps = d["fps"]
    sc.frame_start = 1
    sc.frame_end = d["frames"]
    sc.render.resolution_x = d["w"]
    sc.render.resolution_y = d["h"]
    gp = bpy.data.grease_pencils.new("Risha")
    ob = bpy.data.objects.new("Risha", gp)
    sc.collection.objects.link(ob)
    for i, c in enumerate(d["mats"]):
        m = bpy.data.materials.new("risha_%d" % i)
        bpy.data.materials.create_gpencil_data(m)
        m.grease_pencil.show_stroke = False
        m.grease_pencil.show_fill = True
        lin = [((v + 0.055) / 1.055) ** 2.4 if v > 0.04045 else v / 12.92 for v in c[:3]]
        m.grease_pencil.fill_color = (lin[0], lin[1], lin[2], c[3])
        m.diffuse_color = (lin[0], lin[1], lin[2], c[3])
        gp.materials.append(m)
    for L in d["layers"]:
        layer = gp.layers.new(L["name"])
        layer.opacity = L["opacity"]
        for f, polys in L["frames"]:
            fr = layer.frames.new(f + 1)
            if not polys:
                continue
            dr = fr.drawing
            dr.add_strokes([len(p[1]) // 2 for p in polys])
            pos = []
            for p in polys:
                xs = p[1]
                for k in range(0, len(xs), 2):
                    pos.extend((xs[k], 0.0, xs[k + 1]))
            dr.attributes["position"].data.foreach_set("vector", pos)
            for s, p in zip(dr.strokes, polys):
                s.cyclic = True
                s.material_index = p[0]
    cam_data = bpy.data.cameras.new("Risha camera")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = max(d["w"], d["h"]) / 100.0
    cam = bpy.data.objects.new("Risha camera", cam_data)
    cam.location = (0.0, -10.0, 0.0)
    cam.rotation_euler = (1.5707963, 0.0, 0.0)
    sc.collection.objects.link(cam)
    sc.camera = cam
    if sc.world is None:
        sc.world = bpy.data.worlds.new("Risha")
    bg = tuple(((v + 0.055) / 1.055) ** 2.4 if v > 0.04045 else v / 12.92 for v in d["bg"])
    sc.world.color = bg
    try:
        if sc.world.node_tree:
            for nd in sc.world.node_tree.nodes:
                if nd.type == "BACKGROUND":
                    nd.inputs[0].default_value = (bg[0], bg[1], bg[2], 1.0)
    except Exception:
        pass
    # ألوان مطابقة لريشة: بدون تحويل ألوان سينمائي
    try:
        sc.view_settings.view_transform = "Standard"
        sc.view_settings.look = "None"
    except Exception:
        pass
    return ob

build()
"#))
}

fn interp(n: usize) -> String { vec!["{\"im\":0,\"v1\":0.1,\"v2\":0.5,\"in\":1,\"h\":0,\"s\":false,\"t\":0}"; n].join(",") }

/// قناة موهو متحركة من قيم كل إطار: مفتاح بس للإطارات الي تتغير بيها القيمة (والي قبلها حتى يبقى الخط مستقيم).
fn moho_chan(kind: &str, vals: &[String]) -> String {
    let mut when = vec![]; let mut val = vec![];
    for f in 0..vals.len() {
        let changed = f == 0 || vals[f] != vals[f - 1] || (f + 1 < vals.len() && vals[f + 1] != vals[f]);
        if changed { when.push(f.to_string()); val.push(vals[f].clone()); }
    }
    if when.len() == 2 && val[0] == val[1] { when.truncate(1); val.truncate(1); }
    format!("{{\"type\":\"{kind}\",\"when\":[{}],\"val\":[{}],\"interp\":[{}]}}", when.join(","), val.join(","), interp(when.len()))
}

/// مشروع موهو مثل ما موهو يشتغل: كل طبقة من ريشة طبقة فكتور وحدة، ونقاط أشكالها متحركة (مفاتيح للنقاط).
/// الطبقة الي يتغير عدد نقاطها أو ألوانها بين الإطارات تنكتب كطبقة تبديل بإطار لكل وضع.
/// ينكتب نص مباشرة حتى الملفات الكبيرة ما تخلص الذاكرة.
pub fn moho_project(doc: &Document, frames: &[Vec<VLayer>]) -> String {
    let (w, h) = (doc.width as f32, doc.height as f32);
    let k = h / 2.0; // وحدة موهو: نص ارتفاع المشهد
    let q = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
    let xy = |x: f32, y: f32| format!("{{\"x\":{},\"y\":{}}}", r4((x - w / 2.0) / k), r4((h / 2.0 - y) / k));
    let n = frames.len();
    // ترتيب الطبقات: حسب أول ظهور
    let mut order: Vec<usize> = vec![];
    for fl in frames { for l in fl { if !order.contains(&l.index) { order.push(l.index); } } }
    let polys_of = |l: &VLayer| -> Vec<(u32, f32, Vec<(f32, f32)>)> { l.items.iter().filter_map(|it| if let Item::Poly { color, alpha: a, pts, .. } = it { if pts.len() >= 3 { Some((*color, *a, pts.clone())) } else { None } } else { None }).collect() };
    let shape_json = |ci: usize, base: usize, len: usize, color: u32, a: f32| -> String {
        let c = col01(color);
        let _ = base;
        format!("{{\"id\":{ci},\"has_fill\":true,\"has_outline\":false,\"edges\":{{\"curve\":[{}],\"segment\":[{}]}},\"style\":{{\"fill_color\":{{\"r\":{:.4},\"g\":{:.4},\"b\":{:.4},\"a\":{:.4}}},\"line_color\":{{\"r\":0,\"g\":0,\"b\":0,\"a\":0}},\"line_width\":0.0}}}}",
            vec![ci.to_string(); len].join(","), (0..len).map(|v| v.to_string()).collect::<Vec<_>>().join(","), c[0], c[1], c[2], alpha(color) * a)
    };
    let curves_json = |lens: &[usize]| -> String {
        let mut o = String::new(); let mut base = 0;
        for (ci, len) in lens.iter().enumerate() {
            if ci > 0 { o.push(','); }
            let _ = write!(o, "{{\"num_points\":{len},\"closed\":true,\"points\":[");
            for j in 0..*len { if j > 0 { o.push(','); } let _ = write!(o, "{{\"point\":{},\"segments_on\":true,\"smoothness\":{{\"type\":\"Val\",\"when\":[0],\"val\":[0.0]}}}}", base + j); }
            o.push_str("]}");
            base += len;
        }
        o
    };
    let mut layers_out: Vec<String> = vec![];
    for li in order {
        // وضع الطبقة بكل إطار (أو ما موجودة)
        let per: Vec<Option<&VLayer>> = frames.iter().map(|fl| fl.iter().find(|l| l.index == li)).collect();
        let first = per.iter().flatten().next().unwrap();
        let name = first.name.clone();
        let sig = |l: &VLayer| -> Vec<(u32, usize)> { polys_of(l).iter().map(|(c, a, p)| (c ^ ((a * 255.0) as u32), p.len())).collect() };
        let s0 = sig(first);
        let stable = per.iter().all(|l| l.map_or(false, |l| sig(l) == s0));
        let opacity: Vec<String> = per.iter().map(|l| format!("{:.3}", l.map_or(0.0, |l| l.opacity))).collect();
        let alpha_ch = if opacity.iter().all(|o| o == "1.000") { String::new() } else { format!("\"alpha\":{},", moho_chan("Val", &opacity)) };
        if stable {
            let pf: Vec<Vec<(u32, f32, Vec<(f32, f32)>)>> = per.iter().map(|l| polys_of(l.unwrap())).collect();
            if pf[0].is_empty() { continue; }
            let lens: Vec<usize> = pf[0].iter().map(|p| p.2.len()).collect();
            let mut o = format!("{{\"type\":\"MeshLayer\",\"name\":{},\"visible\":true,\"parent_bone\":-1,{alpha_ch}\"mesh\":{{\"points\":[", q(&name));
            let mut pi = 0;
            for (si, len) in lens.iter().enumerate() { for j in 0..*len {
                let vals: Vec<String> = pf.iter().map(|fp| { let (x, y) = fp[si].2[j]; xy(x, y) }).collect();
                if pi > 0 { o.push(','); }
                let _ = write!(o, "{{\"position\":{},\"width\":{{\"type\":\"Val\",\"when\":[0],\"val\":[1.0]}},\"parent\":-1}}", moho_chan("Vec2", &vals));
                pi += 1;
            } }
            let _ = write!(o, "],\"curves\":[{}],\"shapes\":[", curves_json(&lens));
            let mut base = 0;
            for (ci, (c, a, p)) in pf[0].iter().enumerate() { if ci > 0 { o.push(','); } o.push_str(&shape_json(ci, base, p.len(), *c, *a)); base += p.len(); }
            o.push_str("]}}");
            layers_out.push(o);
        } else {
            // طبقة تبديل: كل وضع مختلف إطار، ومفاتيح التبديل تختار الوضع
            let mut kids: Vec<String> = vec![]; let mut keys: Vec<String> = vec![];
            let mut last_sig: Option<String> = None;
            for (f, l) in per.iter().enumerate() {
                let body = l.map(|l| {
                    let ps = polys_of(l);
                    let lens: Vec<usize> = ps.iter().map(|p| p.2.len()).collect();
                    let pts: Vec<String> = ps.iter().flat_map(|p| p.2.iter().map(|(x, y)| format!("{{\"position\":{{\"type\":\"Vec2\",\"when\":[0],\"val\":[{}]}},\"width\":{{\"type\":\"Val\",\"when\":[0],\"val\":[1.0]}},\"parent\":-1}}", xy(*x, *y)))).collect();
                    let mut base = 0;
                    let shapes: Vec<String> = ps.iter().enumerate().map(|(ci, (c, a, p))| { let s = shape_json(ci, base, p.len(), *c, *a); base += p.len(); s }).collect();
                    format!("\"mesh\":{{\"points\":[{}],\"curves\":[{}],\"shapes\":[{}]}}", pts.join(","), curves_json(&lens), shapes.join(","))
                }).unwrap_or_else(|| "\"mesh\":{\"points\":[],\"curves\":[],\"shapes\":[]}".into());
                if last_sig.as_deref() == Some(body.as_str()) { continue; }
                let kname = format!("{} {:05}", name, f + 1);
                kids.push(format!("{{\"type\":\"MeshLayer\",\"name\":{},\"visible\":true,\"parent_bone\":-1,{}}}", q(&kname), body));
                keys.push((f, kname).0.to_string());
                keys.push(q(&format!("{} {:05}", name, f + 1)));
                last_sig = Some(body);
            }
            let (when, val): (Vec<String>, Vec<String>) = keys.chunks(2).map(|c| (c[0].clone(), c[1].clone())).unzip();

            layers_out.push(format!("{{\"type\":\"SwitchLayer\",\"name\":{},\"visible\":true,{alpha_ch}\"switch_keys\":{{\"type\":\"String\",\"when\":[{}],\"val\":[{}],\"interp\":[{}]}},\"layers\":[{}]}}",
                q(&name), when.join(","), val.join(","), interp(when.len()), kids.join(",")));
        }
    }
    // موهو يرسم أول طبقة بالقائمة فوق
    // موهو: أول طبقة بالقائمة هي الأوطى (نفس ترتيب ريشة)
    let bg = col01(doc.background);
    format!("{{\"project_data\":{{\"width\":{},\"height\":{},\"fps\":{},\"start_frame\":1,\"end_frame\":{},\"back_color\":{{\"r\":{:.4},\"g\":{:.4},\"b\":{:.4},\"a\":1.0}},\"generator\":\"Risha Studio\"}},\"layers\":[{}]}}",
        doc.width, doc.height, doc.fps.max(1), n, bg[0], bg[1], bg[2], layers_out.join(","))
}

fn r4(v: f32) -> f64 { (v as f64 * 10000.0).round() / 10000.0 }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn doc_square() -> Document {
        let mut d = Document::new("t", 200, 100, 12, 3);
        let lid = d.alloc();
        let sid = d.alloc();
        let pts: Vec<Pt> = [(50.0, 20.0), (150.0, 20.0), (150.0, 80.0), (50.0, 80.0)].iter().map(|(x, y)| Pt { x: *x, y: *y, p: 1.0 }).collect();
        let mut layer = Layer::new_draw(lid, "مربع");
        layer.cells = vec![Cell { frame: 0, strokes: vec![Stroke { id: sid, color: 0xFFFF0000, width: 2.0, brush: Brush::Pen, opacity: 1.0, points: pts, fill: Some(0xFF00FF00), closed: true, skin: None, joints: None, flat_caps: false, gradient: None, shade: None }] }];
        d.layers.push(layer);
        d
    }

    #[test]
    fn svg_and_formats_roundtrip() {
        let d = doc_square();
        let s = svg(&d, &HashMap::new(), 0.0, true);
        assert!(s.contains("<path") && s.contains("#00ff00"), "SVG ما بي الشكل الأخضر");
        let ex = export(&d, &HashMap::new(), super::Target::Adobe, |_| {}).unwrap();
        assert!(ex.bytes.starts_with(b"PK"));
        let ex = export(&d, &HashMap::new(), super::Target::Blender, |_| {}).unwrap();
        assert!(String::from_utf8(ex.bytes).unwrap().contains("grease_pencils.new"));
        // موهو: يرجع ينفتح بريشة وبي نفس عدد الإطارات والشكل الأخضر بمكانه
        let ex = export(&d, &HashMap::new(), super::Target::Moho, |_| {}).unwrap();
        let back = crate::io::decode(&crate::import::import_any("x.moho", &ex.bytes).unwrap().0).unwrap().doc;
        assert_eq!(back.frames, 3);
        let a = frame(&d, 1.0); let b = frame(&back, 1.0);
        let area = |ls: &Vec<VLayer>| -> f32 { ls.iter().flat_map(|l| l.items.iter()).map(|it| if let Item::Poly { pts, color, .. } = it { if *color & 0xFFFFFF == 0x00FF00 { poly_area(pts) } else { 0.0 } } else { 0.0 }).sum() };
        let (aa, bb) = (area(&a), area(&b));
        assert!(aa > 1000.0 && (aa - bb).abs() / aa < 0.05, "مساحة الشكل الأخضر تغيرت: {aa} ← {bb}");
    }

    fn poly_area(p: &[(f32, f32)]) -> f32 {
        let mut s = 0.0; for i in 0..p.len() { let (a, b) = (p[i], p[(i + 1) % p.len()]); s += a.0 * b.1 - b.0 * a.1; } (s / 2.0).abs()
    }
}

#[cfg(test)]
mod probe {
    #[test]
    #[ignore]
    fn topology_probe() {
        let p = std::env::var("RISHA_PROBE").unwrap();
        let l = crate::io::decode(&std::fs::read(p).unwrap()).unwrap();
        let d = &l.doc;
        let sig = |f: u32| -> Vec<(usize, Vec<usize>)> { super::frame(d, f as f32).iter().map(|l| (l.index, l.items.iter().map(|it| if let super::Item::Poly { pts, .. } = it { pts.len() } else { 0 }).collect())).collect() };
        let s0 = sig(0);
        let mut same_layers = 0; let mut diff_layers = 0;
        let total: usize = s0.iter().map(|(_, v)| v.iter().sum::<usize>()).sum();
        for (li, v) in &s0 {
            let stable = (1..d.frames).all(|f| sig(f).iter().find(|(i, _)| i == li).map_or(false, |(_, w)| w == v));
            if stable { same_layers += 1 } else { diff_layers += 1 }
        }
        println!("layers stable {same_layers} unstable {diff_layers} points/frame {total}");
    }

    #[test]
    fn ring_becomes_hole_free_pieces() {
        // حلقة: مربع خارجي 0..10 وثقب 3..7 (اتجاه معاكس) — مثل إطار خط مغلق
        let ring = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0), (0.0, 0.0), (3.0, 3.0), (3.0, 7.0), (7.0, 7.0), (7.0, 3.0), (3.0, 3.0)];
        let parts = super::hole_free(&ring);
        assert!(parts.len() >= 2, "{parts:?}");
        let area: f32 = parts.iter().map(|p| { let n = p.len(); (0..n).map(|i| { let (a, b) = (p[i], p[(i + 1) % n]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>().abs() / 2.0 }).sum();
        assert!((area - 84.0).abs() < 0.5, "area {area}");
        // الوسط فارغ: ولا قطعة تحتوي نقطة (5,5)
        let inside = |p: &Vec<(f32, f32)>, x: f32, y: f32| { let mut c = false; let n = p.len(); for i in 0..n { let (a, b) = (p[i], p[(i + n - 1) % n]); if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 { c = !c; } } c };
        assert!(!parts.iter().any(|p| inside(p, 5.0, 5.0)));
        assert!(parts.iter().any(|p| inside(p, 1.0, 5.0)));
    }

}
