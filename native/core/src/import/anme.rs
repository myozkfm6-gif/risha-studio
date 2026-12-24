//! Anime Studio / Moho القديم (‎.anme‎ و‎.moho‎ النصي قبل النسخة 11.2): ملف نصي مرتب بدل JSON.
//! نحوّله لنفس بنية Project.mohoproj حتى يمر على نفس مستورد موهو (عظام، أفعال، تبديل، كاميرا).
//! عدد خانات كل مفتاح يختلف بين النسخ، لذلك نقراها من نهاية السطر (القيمة) وبدايته (الوقت والانتقال).

use serde_json::{json, Map, Value};

pub const MIME: &str = "application/x-vnd.lm_mohodoc";

pub fn is_anme(b: &[u8]) -> bool {
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b);
    b.starts_with(MIME.as_bytes())
}

/// رقم نسخة الصيغة (37 = Anime Studio 9، 46 = Moho 11.2).
pub fn version(b: &[u8]) -> i64 {
    String::from_utf8_lossy(&b[..b.len().min(400)]).lines().find_map(|l| l.trim().strip_prefix("version ").and_then(|v| v.trim().parse().ok())).unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq)]
enum T { W(String), S(String), Open, Close, LB, RB }
struct Tok { t: T, line: u32 }

fn lex(src: &str) -> Vec<Tok> {
    let esc = src.contains("#escaped_quotes");
    let b: Vec<char> = src.chars().collect();
    let (mut i, mut line, mut out, mut fresh) = (0usize, 1u32, Vec::with_capacity(b.len() / 4), true);
    while i < b.len() {
        let c = b[i];
        match c {
            '\n' => { line += 1; i += 1; fresh = true; continue; }
            c if c.is_whitespace() => { i += 1; continue; }
            '#' if fresh => { while i < b.len() && b[i] != '\n' { i += 1; } continue; }
            '[' => { out.push(Tok { t: T::Open, line }); i += 1; }
            ']' => { out.push(Tok { t: T::Close, line }); i += 1; }
            '{' => { out.push(Tok { t: T::LB, line }); i += 1; }
            '}' => { out.push(Tok { t: T::RB, line }); i += 1; }
            '"' => {
                let l0 = line;
                let mut s = String::new();
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if esc && b[i] == '\\' && i + 1 < b.len() && matches!(b[i + 1], '"' | '\\') { i += 1; }
                    if b[i] == '\n' { line += 1; }
                    s.push(b[i]); i += 1;
                }
                i += 1;
                out.push(Tok { t: T::S(s), line: l0 });
            }
            _ => {
                let st = i;
                while i < b.len() && !b[i].is_whitespace() && !matches!(b[i], '[' | ']' | '{' | '}' | '"') { i += 1; }
                out.push(Tok { t: T::W(b[st..i].iter().collect()), line });
            }
        }
        fresh = false;
    }
    out
}

/// نوع قيمة القناة.
#[derive(Clone, Copy, PartialEq)]
enum K { Val, V2, V3, Col, Bool, Str }
impl K {
    fn n(self) -> usize { match self { K::V2 => 2, K::V3 => 3, K::Col => 4, _ => 1 } }
    fn name(self) -> &'static str { match self { K::Val => "Val", K::V2 => "Vec2", K::V3 => "Vec3", K::Col => "Color", K::Bool => "Bool", K::Str => "String" } }
}

/// قنوات الطبقة المعروفة: (الاسم بالنص، القسم بالـJSON، الاسم بداخله، النوع).
const CH: &[(&str, &str, &str, K)] = &[
    ("translation", "transforms", "translation", K::V3), ("scale", "transforms", "scale", K::V3),
    ("rotation_x", "transforms", "rotation_x", K::Val), ("rotation_y", "transforms", "rotation_y", K::Val), ("rotation_z", "transforms", "rotation_z", K::Val),
    ("flip_h", "transforms", "flip_h", K::Bool), ("flip_v", "transforms", "flip_v", K::Bool), ("shear", "transforms", "shear", K::V3),
    ("following", "transforms", "following", K::Val), ("physics_nudge", "transforms", "physics_nudge", K::V2),
    ("visibility", "layer_effects", "visibility", K::Bool), ("blur", "layer_effects", "blur", K::Val), ("alpha", "layer_effects", "alpha", K::Val),
    ("ambient_occlusion", "layer_effects", "ambient_occlusion", K::Val), ("threshold", "layer_effects", "threshold", K::Val),
    ("layer_shadow_on", "layer_shadow", "on", K::Bool), ("layer_shadow_angle", "layer_shadow", "angle", K::Val), ("layer_shadow_offset", "layer_shadow", "offset", K::Val),
    ("layer_shadow_blur", "layer_shadow", "blur", K::Val), ("layer_shadow_expansion", "layer_shadow", "expansion", K::Val), ("layer_shadow_color", "layer_shadow", "color", K::Col),
    ("layer_shading_on", "layer_shading", "on", K::Bool), ("layer_shading_angle", "layer_shading", "angle", K::Val), ("layer_shading_offset", "layer_shading", "offset", K::Val),
    ("layer_shading_blur", "layer_shading", "blur", K::Val), ("layer_shading_contraction", "layer_shading", "contraction", K::Val), ("layer_shading_color", "layer_shading", "color", K::Col),
    ("perspective_shadow_on", "perspective_shadow", "on", K::Bool), ("perspective_shadow_blur", "perspective_shadow", "blur", K::Val), ("perspective_shadow_scale", "perspective_shadow", "scale", K::Val),
    ("perspective_shadow_shear", "perspective_shadow", "shear", K::Val), ("perspective_shadow_color", "perspective_shadow", "color", K::Col),
    ("motion_blur_on", "motion_blur", "on", K::Bool), ("motion_blur_frames", "motion_blur", "frames", K::Val), ("motion_blur_skip", "motion_blur", "skip", K::Val),
    ("motion_blur_alpha_start", "motion_blur", "alpha_start", K::Val), ("motion_blur_alpha_end", "motion_blur", "alpha_end", K::Val), ("motion_blur_radius", "motion_blur", "radius", K::Val),
    ("layer_outline_on", "layer_outline", "on", K::Bool), ("layer_outline_width", "layer_outline", "width", K::Val), ("layer_outline_color", "layer_outline", "color", K::Col),
    ("layer_color_on", "layer_color", "on", K::Bool), ("layer_color", "layer_color", "color", K::Col),
    ("layer_ordering", "", "layer_ordering", K::Str), ("switch_keys", "", "switch_keys", K::Str),
];

struct P { t: Vec<Tok>, i: usize, ids: usize }
type R<A> = Result<A, String>;

fn b_of(s: &str) -> Option<bool> { match s { "true" => Some(true), "false" => Some(false), _ => None } }

impl P {
    fn line(&self) -> u32 { self.t.get(self.i).or(self.t.last()).map_or(0, |t| t.line) }
    fn err<A>(&self, what: &str) -> R<A> { Err(format!("سطر {}: {what}", self.line())) }
    fn peek(&self) -> Option<&T> { self.t.get(self.i).map(|t| &t.t) }
    fn is(&self, t: &T) -> bool { self.peek() == Some(t) }
    fn eat(&mut self, t: &T) -> bool { if self.is(t) { self.i += 1; true } else { false } }
    fn need(&mut self, t: T, what: &str) -> R<()> { if self.eat(&t) { Ok(()) } else { self.err(&format!("كنا ننتظر {what}")) } }
    fn word(&mut self) -> R<String> { match self.peek() { Some(T::W(s)) => { let s = s.clone(); self.i += 1; Ok(s) } _ => self.err("كنا ننتظر كلمة") } }
    fn text(&mut self) -> R<String> { match self.peek() { Some(T::S(s)) => { let s = s.clone(); self.i += 1; Ok(s) } _ => self.err("كنا ننتظر نص بين علامتين") } }
    fn num(&mut self) -> R<f64> { let l = self.line(); self.word()?.parse().map_err(|_| format!("سطر {l}: كنا ننتظر رقم")) }
    fn int(&mut self) -> R<i64> { Ok(self.num()? as i64) }
    /// كلمات من نفس السطر: true/false الجاية (بعض النسخ بيها أكثر من غيرها).
    fn bools(&mut self) -> Vec<bool> {
        let mut v = vec![];
        while let Some(b) = match self.peek() { Some(T::W(s)) => b_of(s), _ => None } { v.push(b); self.i += 1; }
        v
    }
    /// باقي كلمات السطر الحالي.
    fn rest_of(&mut self, line: u32) -> Vec<T> {
        let mut v = vec![];
        while let Some(t) = self.t.get(self.i) {
            if t.line != line || !matches!(t.t, T::W(_) | T::S(_)) { break; }
            v.push(t.t.clone()); self.i += 1;
        }
        v
    }
    /// يتجاوز كتلة مقفولة [ ] أو { } من بدايتها.
    fn skip_block(&mut self) {
        let mut d = 0;
        while let Some(t) = self.peek() {
            match t { T::Open | T::LB => d += 1, T::Close | T::RB => d -= 1, _ => {} }
            self.i += 1;
            if d == 0 { return; }
        }
    }
    fn close_of(&self) -> usize {
        let (mut d, mut i) = (0, self.i);
        while let Some(t) = self.t.get(i) {
            match t.t { T::Open | T::LB => d += 1, T::Close | T::RB => { d -= 1; if d == 0 { return i; } } _ => {} }
            i += 1;
        }
        self.t.len()
    }

    fn chan(&mut self, k: K) -> R<Value> {
        self.need(T::Open, "[ بداية قناة")?;
        let (mut when, mut val, mut interp, mut acts) = (vec![], vec![], vec![], vec![]);
        while !self.eat(&T::Close) {
            match self.word()?.as_str() {
                "keys" => {
                    let n = self.int()?.max(0) as usize;
                    for _ in 0..n {
                        let l = self.line();
                        let r = self.rest_of(l);
                        let d = k.n();
                        if r.len() < d + 2 { return Err(format!("سطر {l}: مفتاح ناقص")); }
                        let f = |t: &T| match t { T::W(s) => s.parse::<f64>().unwrap_or_else(|_| if s == "true" { 1.0 } else { 0.0 }), _ => 0.0 };
                        let (head, tail) = r.split_at(r.len() - d);
                        let h: Vec<f64> = head.iter().map(f).collect();
                        let x: Vec<f64> = tail.iter().map(f).collect();
                        when.push(json!(h[0] as i64));
                        val.push(match k {
                            K::Val => json!(x[0]), K::Bool => json!(x[0] != 0.0),
                            K::V2 => json!({"x": x[0], "y": x[1]}), K::V3 => json!({"x": x[0], "y": x[1], "z": x[2]}),
                            K::Col => json!({"r": x[0], "g": x[1], "b": x[2], "a": x[3]}),
                            K::Str => json!(match &tail[0] { T::S(s) | T::W(s) => s.clone(), _ => String::new() }),
                        });
                        let im = h[1] as i64;
                        let g = |i: usize, d: f64| h.get(i).copied().unwrap_or(d);
                        let mut o = json!({"im": im, "v1": g(2, 0.1), "v2": g(3, 0.5)});
                        let mut at = 4;
                        // بيزيه: أربع خانات لكل محور (زاوية الخروج، الدخول، قوة الخروج، الدخول)
                        if im == 9 && h.len() >= 4 + 4 * d {
                            o["b"] = (0..d).map(|a| json!({"ao": h[4 + a * 4], "ai": h[5 + a * 4], "po": h[6 + a * 4], "pi": h[7 + a * 4]})).collect::<Vec<_>>().into();
                            at += 4 * d;
                        }
                        o["in"] = json!(g(at, 1.0) as i64);
                        o["h"] = json!(g(at + 1, 0.0) as i64);
                        if h.len() > at + 3 { o["s"] = json!(g(at + 2, 0.0) != 0.0); }
                        o["t"] = json!(if h.len() > at + 2 { h[h.len() - 1] as i64 } else { 0 });
                        interp.push(o);
                    }
                }
                "actions" => {
                    let n = self.int()?.max(0);
                    for _ in 0..n { let name = self.text()?; acts.push(json!({"name": name, "pose": self.chan(k)?})); }
                }
                _ => return self.err("قناة حركة غير معروفة"),
            }
        }
        let mut c = json!({"type": k.name(), "ref": false, "when": when, "val": val, "interp": interp});
        if !acts.is_empty() { c["actions"] = acts.into(); }
        Ok(c)
    }

    fn style(&mut self) -> R<Value> {
        let mut o = json!({"type": "Style"});
        o["name"] = self.text()?.into();
        o["define_fill_color"] = self.bools().first().copied().unwrap_or(true).into();
        o["fill_color"] = self.chan(K::Col)?;
        o["define_line_width"] = self.bools().first().copied().unwrap_or(true).into();
        o["line_width"] = self.num()?.into();
        o["define_line_col"] = self.bools().first().copied().unwrap_or(true).into();
        o["line_color"] = self.chan(K::Col)?;
        o["line_caps"] = self.int()?.into();
        // الفرشاة: موجودة من النسخة الي دعمتها فقط
        if let Some(T::S(_)) = self.peek() {
            o["brush_name"] = self.text()?.into();
            if let Some(a) = self.bools().first() { o["brush_align"] = (*a).into(); }
            o["brush_jitter"] = self.num()?.into();
            o["brush_spacing"] = self.num()?.into();
            let b = self.bools();
            if let Some(a) = b.first() { o["brush_randomize"] = (*a).into(); }
            if b.len() > 1 { o["brush_tint"] = b[b.len() - 1].into(); }
        }
        // ثلاث خانات للمؤثرات (تعبئة، تعبئة ثانية، خط): ‎-1‎ = ماكو
        for slot in ["fill_style", "fill_style2", "line_style"] {
            let Some(T::W(_)) = self.peek() else { break };
            let id = self.int()?;
            if id < 0 { continue; }
            o[format!("{slot}_id")] = id.into();
            if id == 9 {
                let kind = self.int()?;
                let thr = self.bools().first().copied().unwrap_or(false);
                let n = self.int()?.max(0);
                let mut g = vec![];
                for _ in 0..n { g.push(json!({"location": self.chan(K::Val)?, "color": self.chan(K::Col)?})); }
                o[slot] = json!({"type": "SS_Gradient2", "gradient_type": kind, "through_alpha": thr, "gradients": g});
            } else {
                // مؤثر ما نعرف خاناته: نتجاوزه لنهاية النمط (اسم النمط الموروث أو النمط الجاي)
                while let Some(t) = self.peek() {
                    match t { T::S(_) | T::Close | T::RB => break, T::Open | T::LB => self.skip_block(), T::W(w) if w == "style" || w == "camera_track" => break, _ => self.i += 1 }
                }
                break;
            }
        }
        Ok(o)
    }

    fn mesh(&mut self) -> R<Value> {
        let end = self.close_of();
        self.need(T::Open, "[ بداية الرسم")?;
        let (mut points, mut curves, mut shapes) = (vec![], vec![], vec![]);
        let mut o = Map::new();
        while self.i < end {
            let w = self.word()?;
            match w.as_str() {
                "points" => for _ in 0..self.int()? {
                    let mut p = json!({"type": "Point"});
                    p["position"] = self.chan(K::V2)?;
                    p["width"] = self.chan(K::Val)?;
                    while self.is(&T::Open) { self.skip_block(); }
                    p["parent"] = self.int()?.into();
                    self.bools();
                    // المنحنيات الي تمر بالنقطة: (منحني، ترتيبها بيه)
                    let n = self.int()?.max(0);
                    let mut cs = vec![];
                    for _ in 0..n { let c = self.int()?; cs.push(json!({"curve": c, "curve_points": self.int()?})); }
                    p["curves"] = cs.into();
                    points.push(p);
                },
                "curves" => for _ in 0..self.int()? {
                    let l = self.line();
                    let head = self.rest_of(l);
                    let n = head.first().and_then(|t| if let T::W(s) = t { s.parse::<usize>().ok() } else { None }).ok_or(format!("سطر {l}: منحني بدون عدد نقاط"))?;
                    let closed = head.get(1).map_or(false, |t| *t == T::W("true".into()));
                    // سطر البروفايل (ثلاث خانات) موجود بالنسخ الأحدث
                    let l = self.line();
                    if self.t[self.i..].iter().take_while(|t| t.line == l).count() >= 3 && !matches!(self.t.get(self.i + 1).map(|t| &t.t), Some(T::W(s)) if b_of(s).is_some()) { self.rest_of(l); }
                    let mut cp = vec![];
                    for _ in 0..n {
                        let p = self.int()?;
                        let on = self.bools().first().copied().unwrap_or(true);
                        let mut q = json!({"point": p, "segments_on": on});
                        if self.is(&T::Open) { q["smoothness"] = self.chan(K::Val)?; } else if let Some(T::W(_)) = self.peek() { let v = self.num()?; q["smoothness"] = json!({"when": [0], "val": [v]}); }
                        cp.push(q);
                    }
                    let mut c = json!({"type": "Curve", "num_points": n, "closed": closed, "points": cp});
                    if self.is(&T::Open) { c["start_percent"] = self.chan(K::Val)?; }
                    if self.is(&T::Open) { c["end_percent"] = self.chan(K::Val)?; }
                    curves.push(c);
                },
                "shapes" => for k in 0..self.int()? {
                    let mut s = json!({"type": "Shape", "id": k});
                    s["name"] = self.text()?.into();
                    let b = self.bools();
                    // محدد؟، تعبئة، خط، تعبئة مسموحة
                    s["has_fill"] = b.get(1).copied().unwrap_or(true).into();
                    s["has_outline"] = b.get(2).copied().unwrap_or(false).into();
                    s["fill_allowed"] = b.get(3).copied().unwrap_or(true).into();
                    for (n, k) in [("effect_scale", K::Val), ("effect_rotation", K::Val), ("effect_offset", K::V2), ("3d_thickness", K::Val)] {
                        if self.is(&T::Open) { s[n] = self.chan(k)?; }
                    }
                    let n = self.int()?.max(0);
                    let (mut c, mut g, mut f) = (vec![], vec![], vec![]);
                    for _ in 0..n {
                        let l = self.line();
                        let r = self.rest_of(l);
                        let x = |i: usize| r.get(i).and_then(|t| if let T::W(s) = t { s.parse::<i64>().ok() } else { None }).unwrap_or(0);
                        c.push(x(0)); g.push(x(1)); f.push(x(2));
                    }
                    s["edges"] = json!({"curve": c, "segment": g, "flag": f});
                    s["style"] = self.style()?;
                    for n in ["inherited_style_name", "inherited_style2_name"] { if let Some(T::S(_)) = self.peek() { s[n] = self.text()?.into(); } }
                    shapes.push(s);
                },
                "groups" => break,
                k => { let l = self.t[self.i - 1].line; let v = self.rest_of(l); if self.is(&T::Open) { self.skip_block(); } o.insert(k.into(), scalar(&v)); }
            }
        }
        self.i = end;
        self.need(T::Close, "] نهاية الرسم")?;
        o.insert("type".into(), "Mesh".into());
        o.insert("next_shape_id".into(), shapes.len().into());
        o.insert("points".into(), points.into());
        o.insert("curves".into(), curves.into());
        o.insert("shapes".into(), shapes.into());
        Ok(o.into())
    }

    fn skeleton(&mut self) -> R<Value> {
        let end = self.close_of();
        self.need(T::Open, "[ بداية العظام")?;
        let (mut bones, mut mode) = (vec![], 1);
        while self.i < end {
            let w = self.word()?;
            match w.as_str() {
                "binding_mode" => mode = self.int()?,
                "bones" => for _ in 0..self.int()? {
                    let mut b = json!({"type": "Bone"});
                    b["name"] = self.text()?.into();
                    b["parent"] = self.int()?.into();
                    b["angle_control_parent"] = self.int()?.into();
                    b["angle_control_scale"] = self.num()?.into();
                    b["pos_control_parent"] = self.int()?.into();
                    b["pos_control_scale"] = json!({"x": self.num()?, "y": self.num()?});
                    b["scale_control_parent"] = self.int()?.into();
                    b["scale_control_scale"] = self.num()?.into();
                    let f = self.bools();
                    b["hidden"] = (f.len() >= 3 && f[1]).into();
                    b["shy"] = (f.len() >= 3 && f[2]).into();
                    b["length"] = self.num()?.into();
                    b["strength"] = self.num()?.into();
                    b["physics_radius"] = self.num()?.into();
                    self.bools();
                    if self.is(&T::Open) { self.skip_block(); }
                    let l = self.line();
                    let r = self.rest_of(l);
                    let g = |i: usize| r.get(i).and_then(|t| if let T::W(s) = t { b_of(s).map(|b| b as i32 as f64).or(s.parse().ok()) } else { None });
                    b["offset"] = json!({"x": g(2).unwrap_or(0.0), "y": g(3).unwrap_or(0.0)});
                    b["fixed_angle"] = (g(4).unwrap_or(0.0) != 0.0).into();
                    b["scaling_mode"] = (g(5).unwrap_or(0.0) as i64).into();
                    b["squash_stretch_scaling"] = g(6).unwrap_or(1.0).into();
                    b["max_auto_scaling"] = g(7).unwrap_or(1.0).into();
                    b["constraints"] = self.bools().first().copied().unwrap_or(false).into();
                    b["min_constraint"] = self.num()?.into();
                    b["max_constraint"] = self.num()?.into();
                    if self.is(&T::Open) { b["bone_dynamics"] = self.chan(K::Bool)?; }
                    let l = self.line();
                    let r: Vec<f64> = self.rest_of(l).iter().map(|t| if let T::W(s) = t { s.parse().unwrap_or(0.0) } else { 0.0 }).collect();
                    for (n, v) in ["torque_force", "spring_force", "damping_force"].iter().zip(r) { b[*n] = v.into(); }
                    b["anim_pos"] = self.chan(K::V2)?;
                    b["anim_angle"] = self.chan(K::Val)?;
                    b["anim_scale"] = self.chan(K::Val)?;
                    // الباقي يختلف حسب النسخة، والثلاثة الأخيرة ثابتة: قفل القدم وهدفه وزاويته
                    let mut at = vec![];
                    while self.is(&T::Open) { at.push(self.i); self.skip_block(); }
                    let back = self.i;
                    let names: &[(&str, K)] = &[("flip_h", K::Bool), ("flip_v", K::Bool), ("target_bone", K::Val), ("anim_parent", K::Val), ("ik_lock", K::Bool), ("ik_parent_target", K::V2), ("ik_global_angle", K::Val)];
                    let pick: Vec<usize> = match at.len() { 0..=2 => vec![], 3 => vec![4, 5, 6], 4 => vec![2, 4, 5, 6], 5 => vec![2, 3, 4, 5, 6], 6 => vec![0, 1, 2, 4, 5, 6], _ => (0..7).collect() };
                    for (p, a) in pick.into_iter().zip(at) { self.i = a; b[names[p].0] = self.chan(names[p].1)?; }
                    self.i = back;
                    bones.push(b);
                },
                _ => { let l = self.t[self.i - 1].line; self.rest_of(l); if self.is(&T::Open) { self.skip_block(); } }
            }
        }
        self.i = end;
        self.need(T::Close, "] نهاية العظام")?;
        Ok(json!({"type": "Skeleton", "binding_mode": mode, "bones": bones}))
    }

    fn layer(&mut self, kind: i64) -> R<Value> {
        let ty = match kind { 1 => "MeshLayer", 2 => "ImageLayer", 3 => "GroupLayer", 4 => "BoneLayer", 5 => "SwitchLayer", 6 => "ParticleLayer", 7 => "NoteLayer", 8 => "Mesh3DLayer", 9 => "AudioLayer", 10 => "PatchLayer", 11 => "TextLayer", _ => "GroupLayer" };
        let mut o = Map::new();
        o.insert("type".into(), ty.into());
        self.need(T::LB, "{ بداية طبقة")?;
        let mut kids: Vec<Value> = vec![];
        let mut target = -1;
        while !self.eat(&T::RB) {
            // نصوص حرة (كلام طبقة الصوت مثلاً) ما تخص الرسم
            if let Some(T::S(_)) = self.peek() { self.i += 1; continue; }
            let l = self.line();
            let w = self.word()?;
            match w.as_str() {
                "layer_type" => { let k = self.int()?; kids.push(self.layer(k)?); continue; }
                "mesh_layer" => { o.insert("mesh_layer".into(), self.layer(1)?); continue; }
                "mesh" => { let m = self.mesh()?; o.insert("mesh".into(), m); continue; }
                "skeleton" => { let m = self.skeleton()?; o.insert("skeleton".into(), m); continue; }
                "target_layer" => { target = self.int()?; continue; }
                "metadata" => {
                    while let Some(T::S(_)) = self.peek() {
                        let k = self.text()?;
                        let v = if let Some(T::S(_)) = self.peek() { self.text()? } else { String::new() };
                        if k == "FlexiBoneSubset" { o.insert("flexi_bone_subset".into(), v.into()); }
                    }
                    continue;
                }
                _ => {}
            }
            let v = self.rest_of(l);
            if self.is(&T::Open) {
                if let Some((_, sec, name, k)) = CH.iter().find(|c| c.0 == w) {
                    let c = self.chan(*k)?;
                    if sec.is_empty() { o.insert(name.to_string(), c); } else {
                        o.entry(sec.to_string()).or_insert_with(|| json!({}))[*name] = c;
                    }
                } else { self.skip_block(); }
                continue;
            }
            if self.is(&T::LB) { self.skip_block(); continue; }
            match w.as_str() {
                "origin" => { let n: Vec<f64> = nums(&v); if n.len() >= 2 { o.insert(w, json!({"x": n[0], "y": n[1]})); } }
                "image" => { o.insert("image_path".into(), scalar(&v)); }
                "audio_file" => { o.insert("audio_path".into(), scalar(&v)); }
                "action" => {}
                _ => { o.insert(w, scalar(&v)); }
            }
        }
        // معرّف ناقص بالملفات القديمة: نولّد واحد ثابت حتى تشتغل الروابط
        if o.get("uuid").and_then(|u| u.as_str()).map_or(true, |u| u.is_empty()) { self.ids += 1; o.insert("uuid".into(), format!("anme-{}", self.ids).into()); }
        if target >= 0 { o.insert("target_index".into(), target.into()); }
        link(&mut kids);
        if !kids.is_empty() || matches!(ty, "GroupLayer" | "BoneLayer" | "SwitchLayer" | "ParticleLayer") { o.insert("layers".into(), kids.into()); }
        Ok(o.into())
    }
}

/// رقعة الطبقة (Patch) بالصيغة القديمة تأشر على ترتيب الأخ؛ الحديثة على معرّفه.
fn link(kids: &mut [Value]) {
    let ids: Vec<Value> = kids.iter().map(|k| k["uuid"].clone()).collect();
    for k in kids.iter_mut() {
        if let Some(i) = k.get("target_index").and_then(|t| t.as_u64()) { if let Some(u) = ids.get(i as usize) { k["target_layer_uuid"] = u.clone(); } }
    }
}

fn nums(v: &[T]) -> Vec<f64> { v.iter().filter_map(|t| if let T::W(s) = t { s.parse().ok() } else { None }).collect() }

fn scalar(v: &[T]) -> Value {
    let one = |t: &T| match t {
        T::S(s) => json!(s),
        T::W(s) => b_of(s).map(|b| json!(b)).or_else(|| s.parse::<i64>().ok().map(|n| json!(n))).or_else(|| s.parse::<f64>().ok().map(|n| json!(n))).unwrap_or_else(|| json!(s)),
        _ => Value::Null,
    };
    match v { [] => Value::Null, [a] => one(a), _ => v.iter().map(one).collect::<Vec<_>>().into() }
}

/// يحوّل نص المشروع القديم لنفس بنية Project.mohoproj.
pub fn to_json(bytes: &[u8]) -> Result<Value, String> {
    let ver = version(bytes);
    let src = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes));
    let mut p = P { t: lex(&src), i: 0, ids: 0 };
    let run = |p: &mut P| -> R<Value> {
        p.word()?; // نوع الملف
        let mut pd = json!({"width": 1280, "height": 720, "start_frame": 1, "end_frame": 48, "fps": 24.0});
        let (mut layers, mut styles, mut cam, mut sound) = (vec![], vec![], json!({}), None);
        while p.peek().is_some() {
            let l = p.line();
            let w = match p.peek() { Some(T::W(_)) => p.word()?, Some(T::Open | T::LB) => { p.skip_block(); continue; } _ => { p.i += 1; continue; } };
            match w.as_str() {
                "layer_type" => { let k = p.int()?; layers.push(p.layer(k)?); continue; }
                "style" => { styles.push(p.style()?); continue; }
                "camera_track" => { cam[&w] = p.chan(K::V3)?; continue; }
                "camera_zoom" | "camera_roll" => { cam[&w] = p.chan(K::Val)?; continue; }
                "camera_pan_tilt" => { cam[&w] = p.chan(K::V2)?; continue; }
                _ => {}
            }
            let v = p.rest_of(l);
            let n = nums(&v);
            match (w.as_str(), n.len()) {
                ("dimensions", 2..) => { pd["width"] = (n[0] as i64).into(); pd["height"] = (n[1] as i64).into(); }
                ("frame_range", 2..) => { pd["start_frame"] = (n[0] as i64).into(); pd["end_frame"] = (n[1] as i64).into(); }
                ("fps", 1..) => pd["fps"] = n[0].into(),
                ("back_color", 3..) => pd["back_color"] = json!({"r": n[0] as i64, "g": n[1] as i64, "b": n[2] as i64, "a": n.get(3).map_or(255, |a| *a as i64)}),
                ("soundtrack", _) => if let Some(T::S(s)) = v.first() { if !s.is_empty() { sound = Some(s.clone()); } },
                _ => {}
            }
        }
        link(&mut layers);
        absolute_widths(&mut layers);
        // صوت المشروع بالنسخ القديمة خانة وحدة، وبالحديثة طبقة صوت
        if let Some(s) = sound { layers.push(json!({"type": "AudioLayer", "name": "صوت", "visible": true, "uuid": "anme-sound", "audio_path": s})); }
        Ok(json!({"mime_type": MIME, "version": ver, "project_data": pd, "styles": styles, "animated_values": cam, "layers": layers}))
    };
    run(&mut p).map_err(|e| format!("ملف Anime Studio نصي (صيغة {ver}) ما گدرنا نقراه: {e}. افتحه بموهو واحفظه من جديد ويفتح هنا."))
}

/// أنمي ستوديو قبل موهو 11: سمك النقطة قيمة مطلقة (0.0055 من ارتفاع المشهد) أو -1 = سمك الشكل، مو نسبة.
/// نعرفها من الأرقام نفسها: النسب حوالي 1، والمطلقة كلها أصغر من 0.2 أو سالبة.
fn absolute_widths(layers: &mut [Value]) {
    fn walk(ls: &mut [Value], f: &mut dyn FnMut(&mut Value)) {
        for l in ls { if let Some(m) = l.get_mut("mesh") { f(m); } if let Some(k) = l.get_mut("layers").and_then(|k| k.as_array_mut()) { walk(k, f); } }
    }
    let (mut n, mut neg, mut big) = (0, 0, 0);
    walk(layers, &mut |m| for p in m["points"].as_array().into_iter().flatten() {
        let w = p["width"]["val"][0].as_f64().unwrap_or(1.0);
        n += 1; neg += (w < 0.0) as usize; big += (w >= 0.2) as usize;
    });
    if n > 0 && (neg > 0 || big == 0) && big * 10 < n { walk(layers, &mut |m| m["abs_width"] = true.into()); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_point_widths_are_absolute() {
        let pt = |w: f64| json!({"width": {"when": [0], "val": [w]}});
        let run = |ws: &[f64]| { let mut l = vec![json!({"layers": [{"mesh": {"points": ws.iter().map(|w| pt(*w)).collect::<Vec<_>>()}}]})]; absolute_widths(&mut l); l[0]["layers"][0]["mesh"]["abs_width"].as_bool().unwrap_or(false) };
        assert!(run(&[-1.0, 0.0055, 0.0035]) && run(&[0.004, 0.0]) && !run(&[1.0, 1.0, 0.0]) && !run(&[1.2, 0.1]));
    }

    #[test]
    fn reads_versions_with_different_key_columns() {
        // نسخة 37 بيها 7 خانات قبل القيمة، و46 بيها 8، وبيزيه يضيف 4 لكل محور
        let mk = |ver: i32, ex: &str| format!("{MIME}\nversion {ver}\n#escaped_quotes\ndimensions 640 360\nframe_range 1 24\nfps 25\nback_color 1 2 3 255\nsoundtrack \"\"\n\n### layers\nlayer_type 5\n{{\n\tname \"a \\\"b\\\"\"\n\tuuid \"u\"\n\torigin 0.5 -0.25\n\tvisible true\n\ttranslation\n\t[\n\t\tkeys 2\n\t\t\t0 1 0.1 0.5 1 0 {ex}0 1 2 3\n\t\t\t7 9 -1 -1 0 0.1 0.2 0.3 0 0 0.4 0.5 0 0 1 1 1 0 {ex}0 4 5 6\n\t\tactions 1\n\t\t\t\"نط\"\n\t\t\t[\n\t\t\t\tkeys 1\n\t\t\t\t\t0 1 0.1 0.5 1 0 {ex}0 7 8 9\n\t\t\t]\n\t]\n\taction \"نط\" 0\n\tswitch_keys\n\t[\n\t\tkeys 1\n\t\t\t0 1 0.1 0.5 1 0 {ex}0 \"palm x\"\n\t]\n\tlayer_type 1\n\t{{\n\t\tname \"palm x\"\n\t}}\n\tlayer_type 10\n\t{{\n\t\tname \"p\"\n\t\ttarget_layer 0\n\t}}\n}}\n");
        for (v, ex) in [(37, ""), (46, "0 ")] {
            let j = to_json(mk(v, ex).as_bytes()).unwrap();
            let l = &j["layers"][0];
            assert_eq!(l["type"], "SwitchLayer"); assert_eq!(l["name"], "a \"b\"");
            assert_eq!(l["origin"]["y"], -0.25);
            let t = &l["transforms"]["translation"];
            assert_eq!(t["when"], json!([0, 7])); assert_eq!(t["val"][1], json!({"x": 4.0, "y": 5.0, "z": 6.0}));
            assert_eq!(t["interp"][1]["b"][1], json!({"ao": 0.0, "ai": 0.0, "po": 0.4, "pi": 0.5}));
            assert_eq!(t["actions"][0]["pose"]["val"][0]["z"], 9.0);
            assert_eq!(l["switch_keys"]["val"][0], "palm x");
            assert_eq!(l["layers"][1]["target_layer_uuid"], l["layers"][0]["uuid"]);
            assert_eq!(j["project_data"]["width"], 640);
        }
        assert!(to_json(format!("{MIME}\nversion 20\nlayer_type 1\n{{\n name 3 [\n").as_bytes()).unwrap_err().contains("صيغة 20"));
    }
}
