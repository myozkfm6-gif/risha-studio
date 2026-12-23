//! قارئ ملفات حركة الجسم BVH (تصوير الحركة / Motion Capture): يحسب مكان كل مفصل بالأبعاد الثلاثة
//! لكل إطار، يسقطه من الكدام على المشهد، ويطلعه عظام ريشة بمفاتيح حركة + هيكل عصي مربوط بيها.
use super::{key, Imported};
use crate::model::*;

#[derive(Clone, Copy)]
enum Ch { Px, Py, Pz, Rx, Ry, Rz }

struct Joint { name: String, parent: Option<usize>, offset: [f64; 3], chans: Vec<Ch>, end: Option<[f64; 3]>, children: Vec<usize> }

type M = [[f64; 4]; 4];
fn ident() -> M { let mut m = [[0.0; 4]; 4]; for i in 0..4 { m[i][i] = 1.0; } m }
fn mul(a: &M, b: &M) -> M { let mut r = [[0.0; 4]; 4]; for i in 0..4 { for j in 0..4 { for k in 0..4 { r[i][j] += a[i][k] * b[k][j]; } } } r }
fn tr(x: f64, y: f64, z: f64) -> M { let mut m = ident(); m[0][3] = x; m[1][3] = y; m[2][3] = z; m }
fn rot(axis: usize, deg: f64) -> M {
    let (s, c) = deg.to_radians().sin_cos(); let mut m = ident();
    let (i, j) = match axis { 0 => (1, 2), 1 => (2, 0), _ => (0, 1) };
    m[i][i] = c; m[i][j] = -s; m[j][i] = s; m[j][j] = c; m
}
fn apply(m: &M, p: [f64; 3]) -> [f64; 3] { [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3]) }

pub fn is_bvh(head: &str) -> bool { head.trim_start().starts_with("HIERARCHY") }

pub fn import(title: &str, bytes: &[u8]) -> Result<Imported, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut tok = text.split_whitespace().peekable();
    let mut joints: Vec<Joint> = vec![];
    let mut stack: Vec<usize> = vec![];
    let num = |t: Option<&str>| -> Result<f64, String> { t.ok_or("ملف BVH مقطوع")?.parse::<f64>().map_err(|_| "رقم غلط بملف BVH".to_string()) };
    if tok.next() != Some("HIERARCHY") { return Err("مو ملف BVH".into()); }
    let mut pending_end = false;
    loop {
        let Some(t) = tok.next() else { return Err("ملف BVH بدون MOTION".into()) };
        match t {
            "ROOT" | "JOINT" => {
                let name = tok.next().unwrap_or("مفصل").to_string();
                let parent = stack.last().copied();
                joints.push(Joint { name, parent, offset: [0.0; 3], chans: vec![], end: None, children: vec![] });
                let id = joints.len() - 1;
                if let Some(p) = parent { joints[p].children.push(id); }
                stack.push(id);
            }
            "End" => { tok.next(); pending_end = true; }
            "{" => {}
            "}" => { if pending_end { pending_end = false; } else { stack.pop(); } }
            "OFFSET" => {
                let v = [num(tok.next())?, num(tok.next())?, num(tok.next())?];
                let j = *stack.last().ok_or("OFFSET برّا مفصل")?;
                if pending_end { joints[j].end = Some(v); } else { joints[j].offset = v; }
            }
            "CHANNELS" => {
                let n = num(tok.next())? as usize;
                let j = *stack.last().ok_or("CHANNELS برّا مفصل")?;
                for _ in 0..n {
                    let c = match tok.next().unwrap_or("") {
                        "Xposition" => Ch::Px, "Yposition" => Ch::Py, "Zposition" => Ch::Pz,
                        "Xrotation" => Ch::Rx, "Yrotation" => Ch::Ry, "Zrotation" => Ch::Rz,
                        o => return Err(format!("قناة BVH مو معروفة: {o}")),
                    };
                    joints[j].chans.push(c);
                }
            }
            "MOTION" => break,
            other => return Err(format!("كلمة مو متوقعة بملف BVH: {other}")),
        }
    }
    if joints.is_empty() { return Err("ملف BVH بدون مفاصل".into()); }
    if tok.next() != Some("Frames:") { return Err("ناقص Frames:".into()); }
    let nframes = num(tok.next())? as usize;
    if tok.next() != Some("Frame") || tok.next() != Some("Time:") { return Err("ناقص Frame Time:".into()); }
    let ft = num(tok.next())?.max(1e-4);
    let nch: usize = joints.iter().map(|j| j.chans.len()).sum();
    let mut rows: Vec<Vec<f64>> = Vec::with_capacity(nframes);
    for _ in 0..nframes {
        let mut r = Vec::with_capacity(nch);
        for _ in 0..nch { match tok.next() { Some(v) => r.push(v.parse::<f64>().map_err(|_| "رقم حركة غلط")?), None => break } }
        if r.len() < nch { break; }
        rows.push(r);
    }
    if rows.is_empty() { return Err("ملف BVH ما بيه إطارات حركة".into()); }
    let mut notes = vec![];
    if rows.len() < nframes { notes.push(format!("الملف مقطوع: انقرت {} إطار من {nframes}", rows.len())); }
    // مكان كل مفصل (ونهاية كل طرف) بالأبعاد الثلاثة لإطار
    let solve = |row: &[f64]| -> Vec<([f64; 3], Option<[f64; 3]>)> {
        let mut g: Vec<M> = Vec::with_capacity(joints.len());
        let mut k = 0;
        let mut out = vec![];
        for j in &joints {
            let mut pos = j.offset;
            let mut local = ident();
            let mut rots: Vec<M> = vec![];
            for c in &j.chans {
                let v = row[k]; k += 1;
                match c { Ch::Px => pos[0] = j.offset[0] + v, Ch::Py => pos[1] = j.offset[1] + v, Ch::Pz => pos[2] = j.offset[2] + v,
                    Ch::Rx => rots.push(rot(0, v)), Ch::Ry => rots.push(rot(1, v)), Ch::Rz => rots.push(rot(2, v)) }
            }
            local = mul(&local, &tr(pos[0], pos[1], pos[2]));
            for r in &rots { local = mul(&local, r); }
            let m = match j.parent { Some(p) => mul(&g[p], &local), None => local };
            out.push((apply(&m, [0.0; 3]), j.end.map(|e| apply(&m, e))));
            g.push(m);
        }
        out
    };
    // الإطارات بـ24 بالثانية، وحد دقيقة
    let fps = 24u32;
    let dur = rows.len() as f64 * ft;
    let mut frames = ((dur * fps as f64).round() as u32).max(1);
    if frames > fps * 60 { notes.push(format!("الحركة طويلة ({:.0} ثانية): أخذنا أول دقيقة", dur)); frames = fps * 60; }
    let src_of = |f: u32| ((f as f64 / fps as f64 / ft).round() as usize).min(rows.len() - 1);
    let solved: Vec<_> = (0..frames).map(|f| solve(&rows[src_of(f)])).collect();
    // ملاءمة المشهد (منظر من الكدام: x لليمين، y للفوك)
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for s in &solved { for (p, e) in s { for q in std::iter::once(p).chain(e.iter()) { x0 = x0.min(q[0]); x1 = x1.max(q[0]); y0 = y0.min(q[1]); y1 = y1.max(q[1]); } } }
    let (w, h) = (1280f64, 720f64);
    let k = ((w * 0.8) / (x1 - x0).max(1e-3)).min((h * 0.8) / (y1 - y0).max(1e-3));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let pr = |p: &[f64; 3]| ((w / 2.0 + (p[0] - cx) * k) as f32, (h / 2.0 - (p[1] - cy) * k) as f32);
    // هدف كل عظمة: أول ابن، أو نهاية الطرف
    let tip = |s: &Vec<([f64; 3], Option<[f64; 3]>)>, j: usize| -> Option<(f32, f32)> {
        joints[j].children.first().map(|c| pr(&s[*c].0)).or_else(|| s[j].1.as_ref().map(|e| pr(e)))
    };
    // زوايا العظام بإطار (بالمشهد)، والعظمة القصيرة كلش تاخذ زاوية أبوها
    let angles = |s: &Vec<([f64; 3], Option<[f64; 3]>)>| -> Vec<f32> {
        let mut a = vec![0f32; joints.len()];
        for j in 0..joints.len() {
            let p = pr(&s[j].0);
            let par = joints[j].parent.map(|q| a[q]).unwrap_or(0.0);
            a[j] = match tip(s, j) { Some(t) if (t.0 - p.0).hypot(t.1 - p.1) > 0.5 => (t.1 - p.1).atan2(t.0 - p.0), _ => par };
        }
        a
    };
    let local = |s: &Vec<([f64; 3], Option<[f64; 3]>)>, a: &[f32], j: usize| -> (f32, f32, f32) {
        let p = pr(&s[j].0);
        match joints[j].parent {
            None => (p.0, p.1, a[j]),
            Some(q) => { let pp = pr(&s[q].0); let (dx, dy) = (p.0 - pp.0, p.1 - pp.1); let (sn, cs) = (-a[q]).sin_cos(); (dx * cs - dy * sn, dx * sn + dy * cs, a[j] - a[q]) }
        }
    };
    let mut im = Imported::new("BVH (حركة الجسم)", title, w as u32, h as u32, fps, frames);
    im.notes = notes;
    let s0 = &solved[0];
    let a0 = angles(s0);
    let mut ids = vec![];
    for j in 0..joints.len() {
        let id = im.doc.alloc();
        let (x, y, r) = local(s0, &a0, j);
        let p = pr(&s0[j].0);
        let len = tip(s0, j).map(|t| (t.0 - p.0).hypot(t.1 - p.1)).unwrap_or(8.0).max(4.0);
        im.doc.bones.push(Bone::new(id, &joints[j].name, joints[j].parent.map(|q| ids[q]), x, y, r, len));
        ids.push(id);
    }
    // مفاتيح: مكان كل مفصل ودورانه بكل إطار، بدون قفزات بالزاوية
    let mut tx: Vec<Vec<Key>> = vec![vec![]; joints.len()];
    let mut ty = tx.clone(); let mut trr = tx.clone();
    let mut prev: Vec<f32> = (0..joints.len()).map(|j| local(s0, &a0, j).2).collect();
    for (f, s) in solved.iter().enumerate() {
        let a = angles(s);
        for j in 0..joints.len() {
            let (x, y, mut r) = local(s, &a, j);
            while r - prev[j] > std::f32::consts::PI { r -= std::f32::consts::TAU; }
            while r - prev[j] < -std::f32::consts::PI { r += std::f32::consts::TAU; }
            prev[j] = r;
            tx[j].push(key(f as f32, x, Interp::Linear)); ty[j].push(key(f as f32, y, Interp::Linear)); trr[j].push(key(f as f32, r, Interp::Linear));
        }
    }
    for j in 0..joints.len() {
        for (ch, ks) in [(Channel::X, std::mem::take(&mut tx[j])), (Channel::Y, std::mem::take(&mut ty[j])), (Channel::Rot, std::mem::take(&mut trr[j]))] {
            im.doc.tracks.push(Track { target: Target::Bone(ids[j]), channel: ch, keys: ks });
        }
    }
    // هيكل عصي مربوط بالعظام: كل خط من المفصل لابنه، ونهاية الطرف تتبع عظمتها، والراس دائرة
    let lid = im.doc.alloc();
    let mut layer = Layer::new_draw(lid, "الهيكل");
    let mut strokes = vec![];
    let ink = 0xFF2B2B33u32;
    let skin1 = |b: Id| SkinW::from_pairs(vec![(b, 1.0)]);
    for j in 0..joints.len() {
        let p = pr(&s0[j].0);
        let mut segs: Vec<((f32, f32), Id)> = joints[j].children.iter().map(|c| (pr(&s0[*c].0), ids[*c])).collect();
        if let Some(e) = &s0[j].1 { segs.push((pr(e), ids[j])); }
        for (t, tb) in segs {
            if (t.0 - p.0).hypot(t.1 - p.1) < 0.5 { continue; }
            let mut st = super::stroke(im.doc.alloc(), &[p, t], ink, 6.0, None, false, 1.0);
            st.skin = Some(vec![skin1(ids[j]), skin1(tb)]);
            strokes.push(st);
        }
        if joints[j].name.to_lowercase().contains("head") {
            let c = tip(s0, j).map(|t| ((p.0 + t.0) / 2.0, (p.1 + t.1) / 2.0)).unwrap_or(p);
            let r = 22.0f32;
            let ring: Vec<(f32, f32)> = (0..24).map(|i| { let a = i as f32 / 24.0 * std::f32::consts::TAU; (c.0 + r * a.cos(), c.1 + r * a.sin()) }).collect();
            let mut st = super::stroke(im.doc.alloc(), &ring, ink, 5.0, Some(0xFFF2D7B6), true, 1.0);
            st.skin = Some(vec![skin1(ids[j]); ring.len()]);
            strokes.push(st);
        }
    }
    layer.cells = vec![Cell { frame: 0, strokes }];
    im.doc.layers.push(layer);
    im.notes.push(format!("{} مفصل، {} إطار — منظر من الكدام (العمق ما يبين)", joints.len(), frames));
    Ok(im)
}
