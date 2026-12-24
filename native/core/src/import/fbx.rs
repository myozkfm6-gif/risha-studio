//! استيراد FBX الثنائي (Mixamo، Blender، Maya، 3ds Max...): شخصية ثلاثية الأبعاد تصير دمية ثنائية بريشة.
//!
//! الطريقة: نقرا الهيكل (العظام) والشبكة وأوزان الربط وصورة الألوان والحركة. بعدين نرسم كل جزء من
//! الجسم (جذع، راس، ذراع، رجل...) صورةً من الأمام بألوانه الحقيقية، ونحطها على شبكة تشويه مربوطة بعظام
//! ريشة بنفس أوزان الملف، فتنثني مثل الأصل. العظام الثنائية تنحسب من إسقاط الهيكل الثلاثي على الشاشة،
//! والحركة (إذا موجودة) تنخبز مفاتيح للعظام وترتيب الأجزاء بالعمق.
//! صادقين: المنظر من الأمام بس، والجزء صورة مسطحة (لفة الجسم 3D ما تبين كحجم).

use super::{key, Imported};
use crate::model::*;
use crate::raster::{encode_png, Rgba};
use std::collections::HashMap;

// ---------------- قراءة الملف الثنائي ----------------

#[derive(Clone, Debug)]
enum P { I(i64), F(f64), S(String), Raw(Vec<u8>), AI(Vec<i64>), AF(Vec<f64>) }
#[derive(Debug)]
struct Node { name: String, props: Vec<P>, kids: Vec<Node> }

impl Node {
    fn kid(&self, n: &str) -> Option<&Node> { self.kids.iter().find(|k| k.name == n) }
    fn kids<'a>(&'a self, n: &'a str) -> impl Iterator<Item = &'a Node> + 'a { self.kids.iter().filter(move |k| k.name == n) }
    fn s(&self, i: usize) -> &str { match self.props.get(i) { Some(P::S(s)) => s, _ => "" } }
    fn i(&self, i: usize) -> i64 { match self.props.get(i) { Some(P::I(v)) => *v, Some(P::F(v)) => *v as i64, _ => 0 } }
    fn f(&self, i: usize) -> f64 { match self.props.get(i) { Some(P::F(v)) => *v, Some(P::I(v)) => *v as f64, _ => 0.0 } }
    fn af(&self) -> Vec<f64> { match self.props.first() { Some(P::AF(v)) => v.clone(), Some(P::AI(v)) => v.iter().map(|x| *x as f64).collect(), _ => vec![] } }
    fn ai(&self) -> Vec<i64> { match self.props.first() { Some(P::AI(v)) => v.clone(), Some(P::AF(v)) => v.iter().map(|x| *x as i64).collect(), _ => vec![] } }
    fn kaf(&self, n: &str) -> Vec<f64> { self.kid(n).map(|k| k.af()).unwrap_or_default() }
    fn kai(&self, n: &str) -> Vec<i64> { self.kid(n).map(|k| k.ai()).unwrap_or_default() }
    fn kstr(&self, n: &str) -> String { self.kid(n).map(|k| k.s(0).to_string()).unwrap_or_default() }
    /// خاصية من Properties70: القيم بعد الاسم والنوع والوصف والعلامات.
    fn prop(&self, n: &str) -> Option<&Node> {
        self.kid("Properties70").and_then(|p| p.kids.iter().find(|k| k.name == "P" && k.s(0) == n))
    }
    fn v3(&self, n: &str, d: [f64; 3]) -> [f64; 3] { self.prop(n).map(|p| [p.f(4), p.f(5), p.f(6)]).unwrap_or(d) }
    fn pi(&self, n: &str, d: i64) -> i64 { self.prop(n).map(|p| p.i(4)).unwrap_or(d) }
}

struct Rd<'a> { d: &'a [u8], o: usize }
impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.o + n > self.d.len() { return Err("ملف FBX مقطوع".into()); }
        let s = &self.d[self.o..self.o + n]; self.o += n; Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> { Ok(self.take(1)?[0]) }
    fn u32(&mut self) -> Result<u32, String> { Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap())) }
    fn u64(&mut self) -> Result<u64, String> { Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap())) }
}

fn arr(r: &mut Rd, t: u8) -> Result<P, String> {
    let (n, enc, cl) = (r.u32()? as usize, r.u32()?, r.u32()? as usize);
    let raw = r.take(cl)?;
    let data: Vec<u8> = if enc == 1 {
        use std::io::Read;
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(raw).read_to_end(&mut out).map_err(|e| format!("مصفوفة FBX مضغوطة تالفة: {e}"))?;
        out
    } else { raw.to_vec() };
    let sz = match t { b'f' | b'i' => 4, b'd' | b'l' => 8, _ => 1 };
    if data.len() < n * sz { return Err("مصفوفة FBX ناقصة".into()); }
    Ok(match t {
        b'f' => P::AF(data.chunks(4).take(n).map(|c| f32::from_le_bytes(c.try_into().unwrap()) as f64).collect()),
        b'd' => P::AF(data.chunks(8).take(n).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect()),
        b'i' => P::AI(data.chunks(4).take(n).map(|c| i32::from_le_bytes(c.try_into().unwrap()) as i64).collect()),
        b'l' => P::AI(data.chunks(8).take(n).map(|c| i64::from_le_bytes(c.try_into().unwrap())).collect()),
        _ => P::AI(data.iter().take(n).map(|b| *b as i64).collect()),
    })
}

fn node(r: &mut Rd, big: bool) -> Result<Option<Node>, String> {
    let (end, np, _pl) = if big { (r.u64()? as usize, r.u64()?, r.u64()?) } else { (r.u32()? as usize, r.u32()? as u64, r.u32()? as u64) };
    let nl = r.u8()? as usize;
    if end == 0 { return Ok(None); }
    let name = String::from_utf8_lossy(r.take(nl)?).to_string();
    let mut props = Vec::with_capacity(np as usize);
    for _ in 0..np {
        let t = r.u8()?;
        props.push(match t {
            b'Y' => P::I(i16::from_le_bytes(r.take(2)?.try_into().unwrap()) as i64),
            b'C' => P::I(r.u8()? as i64),
            b'I' => P::I(i32::from_le_bytes(r.take(4)?.try_into().unwrap()) as i64),
            b'F' => P::F(f32::from_le_bytes(r.take(4)?.try_into().unwrap()) as f64),
            b'D' => P::F(f64::from_le_bytes(r.take(8)?.try_into().unwrap())),
            b'L' => P::I(i64::from_le_bytes(r.take(8)?.try_into().unwrap())),
            b'S' => { let n = r.u32()? as usize; P::S(String::from_utf8_lossy(r.take(n)?).to_string()) }
            b'R' => { let n = r.u32()? as usize; P::Raw(r.take(n)?.to_vec()) }
            b'f' | b'd' | b'l' | b'i' | b'b' | b'c' => arr(r, t)?,
            _ => return Err(format!("نوع خاصية FBX مو معروف ({})", t as char)),
        });
    }
    let mut kids = vec![];
    if end > r.d.len() { return Err("ملف FBX مقطوع".into()); }
    while r.o < end {
        match node(r, big)? { Some(k) => kids.push(k), None => break }
    }
    r.o = end;
    Ok(Some(Node { name, props, kids }))
}

pub fn is_fbx(b: &[u8]) -> bool { b.starts_with(b"Kaydara FBX Binary") }

fn parse(b: &[u8]) -> Result<Vec<Node>, String> {
    let ver = u32::from_le_bytes(b[23..27].try_into().unwrap());
    let big = ver >= 7500;
    let mut r = Rd { d: b, o: 27 };
    let mut out = vec![];
    while r.o + 13 < b.len() {
        match node(&mut r, big)? { Some(n) => out.push(n), None => break }
    }
    Ok(out)
}

// ---------------- رياضيات ----------------

type M = [[f64; 4]; 4];
fn ident() -> M { let mut m = [[0.0; 4]; 4]; for i in 0..4 { m[i][i] = 1.0; } m }
fn mul(a: &M, b: &M) -> M { let mut r = [[0.0; 4]; 4]; for i in 0..4 { for j in 0..4 { for k in 0..4 { r[i][j] += a[i][k] * b[k][j]; } } } r }
fn tr(v: [f64; 3]) -> M { let mut m = ident(); m[0][3] = v[0]; m[1][3] = v[1]; m[2][3] = v[2]; m }
fn sc(v: [f64; 3]) -> M { let mut m = ident(); m[0][0] = v[0]; m[1][1] = v[1]; m[2][2] = v[2]; m }
fn rot1(axis: usize, deg: f64) -> M {
    let (s, c) = deg.to_radians().sin_cos(); let mut m = ident();
    let (i, j) = match axis { 0 => (1, 2), 1 => (2, 0), _ => (0, 1) };
    m[i][i] = c; m[i][j] = -s; m[j][i] = s; m[j][j] = c; m
}
/// أويلر FBX حسب RotationOrder (0 = XYZ: يتطبق X أول).
fn euler(v: [f64; 3], order: i64) -> M {
    let ord: [usize; 3] = match order { 1 => [0, 2, 1], 2 => [1, 2, 0], 3 => [1, 0, 2], 4 => [2, 0, 1], 5 => [2, 1, 0], _ => [0, 1, 2] };
    let mut m = ident();
    for a in ord { m = mul(&rot1(a, v[a]), &m); }
    m
}
fn transpose3(m: &M) -> M { let mut r = ident(); for i in 0..3 { for j in 0..3 { r[i][j] = m[j][i]; } } r }
fn apply(m: &M, p: [f64; 3]) -> [f64; 3] { [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3]) }
fn from_fbx(a: &[f64]) -> Option<M> {
    if a.len() < 16 { return None; }
    let mut m = [[0.0; 4]; 4];
    for i in 0..4 { for j in 0..4 { m[i][j] = a[j * 4 + i]; } }
    Some(m)
}
fn inv(m: &M) -> M {
    // معكوس مصفوفة تحويل (دوران/حجم/ميلان + إزاحة)
    let a = |i: usize, j: usize| m[i][j];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 { return ident(); }
    let mut r = ident();
    r[0][0] = (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) / det; r[0][1] = (a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2)) / det; r[0][2] = (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1)) / det;
    r[1][0] = (a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2)) / det; r[1][1] = (a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0)) / det; r[1][2] = (a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2)) / det;
    r[2][0] = (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0)) / det; r[2][1] = (a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1)) / det; r[2][2] = (a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0)) / det;
    let t = [m[0][3], m[1][3], m[2][3]];
    for i in 0..3 { r[i][3] = -(r[i][0] * t[0] + r[i][1] * t[1] + r[i][2] * t[2]); }
    r
}

// ---------------- المشهد ----------------

const TICK: f64 = 46_186_158_000.0;

struct Model { name: String, class: String, parent: Option<i64>, node_idx: usize }
struct Curve { t: Vec<i64>, v: Vec<f64> }
impl Curve {
    fn at(&self, tk: i64) -> f64 {
        if self.v.is_empty() { return 0.0; }
        let n = self.t.len().min(self.v.len());
        if tk <= self.t[0] { return self.v[0]; }
        if tk >= self.t[n - 1] { return self.v[n - 1]; }
        let i = self.t[..n].partition_point(|&x| x <= tk);
        let (t0, t1, v0, v1) = (self.t[i - 1], self.t[i], self.v[i - 1], self.v[i]);
        v0 + (v1 - v0) * ((tk - t0) as f64 / (t1 - t0).max(1) as f64)
    }
}

fn short(n: &str) -> String {
    let n = n.split('\0').next().unwrap_or(n);
    let n = n.rsplit(':').next().unwrap_or(n);
    n.to_string()
}

pub fn import(title: &str, bytes: &[u8]) -> Result<Imported, String> { import_with(title, bytes, &HashMap::new()) }

/// مثل import، ويلگه صور الألوان غير المدموجة من ملفات الحزمة بالاسم.
pub fn import_with(title: &str, bytes: &[u8], files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let top = parse(bytes)?;
    let find = |n: &str| top.iter().find(|x| x.name == n);
    let objects = find("Objects").ok_or("ملف FBX بدون Objects")?;
    let conns = find("Connections").ok_or("ملف FBX بدون Connections")?;
    let gs = find("GlobalSettings");
    let up_axis = gs.map(|g| g.pi("UpAxis", 1)).unwrap_or(1);
    let fps = match gs.map(|g| g.pi("TimeMode", 6)).unwrap_or(6) { 1 => 120.0, 2 => 100.0, 3 => 60.0, 4 => 50.0, 5 => 48.0, 7 => 30.0, 8 => 30.0, 9 => 29.97, 10 => 25.0, 11 => 24.0, 13 => 23.976, 14 => gs.map(|g| g.prop("CustomFrameRate").map(|p| p.f(4)).unwrap_or(30.0)).unwrap_or(30.0), _ => 30.0 };
    let fps = if fps > 0.0 { fps } else { 30.0 };

    let objs: HashMap<i64, usize> = objects.kids.iter().enumerate().map(|(i, k)| (k.i(0), i)).collect();
    let obj = |id: i64| objs.get(&id).map(|&i| &objects.kids[i]);
    // الوصلات: ابن → [(أب، خاصية)] وأب → [(ابن، خاصية)]
    let mut up: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
    let mut down: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
    for c in conns.kids("C") {
        let (ch, pa, pr) = (c.i(1), c.i(2), c.s(3).to_string());
        up.entry(ch).or_default().push((pa, pr.clone()));
        down.entry(pa).or_default().push((ch, pr));
    }
    let kids_of = |id: i64, class: &str| -> Vec<i64> {
        down.get(&id).map(|v| v.iter().filter(|(c, _)| obj(*c).map_or(false, |o| o.name == class)).map(|(c, _)| *c).collect()).unwrap_or_default()
    };

    // الموديلات (عظام، شبكات، فراغات)
    let mut models: HashMap<i64, Model> = HashMap::new();
    for (i, k) in objects.kids.iter().enumerate() {
        if k.name != "Model" { continue; }
        let id = k.i(0);
        let parent = up.get(&id).and_then(|v| v.iter().find(|(p, pr)| pr.is_empty() && obj(*p).map_or(false, |o| o.name == "Model")).map(|x| x.0));
        models.insert(id, Model { name: short(k.s(1)), class: k.s(2).to_string(), parent, node_idx: i });
    }

    // منحنيات الحركة: (موديل، T/R/S) → 3 منحنيات
    let mut anim: HashMap<(i64, u8), [Option<Curve>; 3]> = HashMap::new();
    let (mut tmin, mut tmax) = (i64::MAX, i64::MIN);
    for k in objects.kids.iter().filter(|k| k.name == "AnimationCurveNode") {
        let cn = k.i(0);
        let Some((mid, which)) = up.get(&cn).and_then(|v| v.iter().find_map(|(p, pr)| {
            let w = match pr.as_str() { "Lcl Translation" => b'T', "Lcl Rotation" => b'R', "Lcl Scaling" => b'S', _ => return None };
            models.contains_key(p).then_some((*p, w))
        })) else { continue };
        let mut cs: [Option<Curve>; 3] = [None, None, None];
        for (c, pr) in down.get(&cn).cloned().unwrap_or_default() {
            let Some(cv) = obj(c) else { continue };
            if cv.name != "AnimationCurve" { continue; }
            let ax = match pr.as_str() { "d|X" => 0, "d|Y" => 1, "d|Z" => 2, _ => continue };
            let t = cv.kai("KeyTime");
            let v = cv.kaf("KeyValueFloat");
            if let (Some(a), Some(b)) = (t.first(), t.last()) { tmin = tmin.min(*a); tmax = tmax.max(*b); }
            cs[ax] = Some(Curve { t, v });
        }
        anim.insert((mid, which), cs);
    }
    // مدة الحركة من الـStack إذا موجود
    if let Some(st) = objects.kids.iter().find(|k| k.name == "AnimationStack") {
        if let (Some(a), Some(b)) = (st.prop("LocalStart"), st.prop("LocalStop")) {
            let (a, b) = (a.i(4), b.i(4));
            // نعتمد مدة المفاتيح نفسها (Mixamo يكتب بالـStack مدة غلط)؛ الـStack بس إذا ماكو مفاتيح
            if b > a && tmin == i64::MAX { tmin = a; tmax = b; }
        }
    }
    let animated = anim.values().any(|cs| cs.iter().flatten().any(|c| {
        let v = &c.v; v.len() > 1 && v.iter().any(|x| (x - v[0]).abs() > 1e-4)
    }));
    let nframes: u32 = if animated && tmax > tmin { (((tmax - tmin) as f64 / TICK * fps).round() as u32 + 1).min(fps as u32 * 120) } else { 1 };

    // تحويل موديل محلي بوقت معين
    let local = |id: i64, tk: Option<i64>| -> M {
        let m = &models[&id];
        let n = &objects.kids[m.node_idx];
        let mut t = n.v3("Lcl Translation", [0.0; 3]);
        let mut r = n.v3("Lcl Rotation", [0.0; 3]);
        let mut s = n.v3("Lcl Scaling", [1.0; 3]);
        if let Some(tk) = tk {
            for (w, v) in [(b'T', &mut t), (b'R', &mut r), (b'S', &mut s)] {
                if let Some(cs) = anim.get(&(id, w)) { for a in 0..3 { if let Some(c) = &cs[a] { v[a] = c.at(tk); } } }
            }
        }
        let ord = n.pi("RotationOrder", 0);
        let pre = euler(n.v3("PreRotation", [0.0; 3]), 0);
        let post = transpose3(&euler(n.v3("PostRotation", [0.0; 3]), 0));
        let roff = n.v3("RotationOffset", [0.0; 3]);
        let rp = n.v3("RotationPivot", [0.0; 3]);
        let soff = n.v3("ScalingOffset", [0.0; 3]);
        let sp = n.v3("ScalingPivot", [0.0; 3]);
        // L = T · Roff · Rp · Rpre · R · Rpost⁻¹ · Rp⁻¹ · Soff · Sp · S · Sp⁻¹
        let mut m = tr(t);
        for x in [tr(roff), tr(rp), pre, euler(r, ord), post, tr([-rp[0], -rp[1], -rp[2]]), tr(soff), tr(sp), sc(s), tr([-sp[0], -sp[1], -sp[2]])] { m = mul(&m, &x); }
        m
    };
    let global = |id: i64, tk: Option<i64>| -> M {
        let mut chain = vec![id];
        let mut c = id;
        while let Some(p) = models[&c].parent { if chain.contains(&p) { break; } chain.push(p); c = p; }
        let mut m = ident();
        for id in chain.iter().rev() { m = mul(&m, &local(*id, tk)); }
        m
    };

    // العظام: LimbNode (وكل موديل مربوط بـCluster)
    let mut cluster_bone: HashMap<i64, i64> = HashMap::new();
    for k in objects.kids.iter().filter(|k| k.name == "Deformer" && k.s(2) == "Cluster") {
        if let Some(b) = kids_of(k.i(0), "Model").first() { cluster_bone.insert(k.i(0), *b); }
    }
    let is_bone = |id: i64| models.get(&id).map_or(false, |m| m.class == "LimbNode" || m.class == "Root") || cluster_bone.values().any(|b| *b == id);
    // ترتيب شجري: الأب قبل الابن
    let mut bones: Vec<i64> = vec![];
    {
        let mut all: Vec<i64> = models.keys().copied().filter(|id| is_bone(*id)).collect();
        all.sort_by_key(|id| models[id].node_idx);
        let depth = |id: i64| { let mut d = 0; let mut c = id; while let Some(p) = models[&c].parent { d += 1; c = p; if d > 500 { break; } } d };
        all.sort_by_key(|id| (depth(*id), models[id].node_idx));
        bones = all;
    }
    if bones.is_empty() { return Err("ملف FBX بدون هيكل عظمي (عظام). المدعوم حالياً: شخصيات بعظام وجلد مثل Mixamo".into()); }
    let bidx: HashMap<i64, usize> = bones.iter().enumerate().map(|(i, b)| (*b, i)).collect();
    let bparent: Vec<Option<usize>> = bones.iter().map(|b| {
        let mut c = *b;
        while let Some(p) = models[&c].parent { if let Some(&i) = bidx.get(&p) { return Some(i); } c = p; }
        None
    }).collect();
    let mut bchildren: Vec<Vec<usize>> = vec![vec![]; bones.len()];
    for (i, p) in bparent.iter().enumerate() { if let Some(p) = p { bchildren[*p].push(i); } }

    // المحاور: نرجّع (أفقي، عمودي لفوك، عمق نحو الكامرة)
    let axes = |p: [f64; 3]| -> [f64; 3] { if up_axis == 2 { [p[0], p[2], -p[1]] } else { [p[0], p[1], p[2]] } };

    // ---------- الشبكات ----------
    let mut meshes: Vec<MeshData> = vec![];
    let mut textures: Vec<Rgba> = vec![];
    let mut tex_of_video: HashMap<i64, usize> = HashMap::new();
    let mut notes: Vec<String> = vec![];
    let mut bind_err = 0.0f64;
    for g in objects.kids.iter().filter(|k| k.name == "Geometry" && k.s(2) == "Mesh") {
        let gid = g.i(0);
        let verts = g.kaf("Vertices");
        let pvi = g.kai("PolygonVertexIndex");
        if verts.len() < 9 || pvi.is_empty() { continue; }
        let nv = verts.len() / 3;
        let mesh_model = up.get(&gid).and_then(|v| v.iter().find(|(p, _)| models.contains_key(p)).map(|x| x.0));
        // الأوزان ومكان الربط
        let mut w: Vec<Vec<(usize, f64)>> = vec![vec![]; nv];
        let mut bind: Option<M> = None;
        for sk in kids_of(gid, "Deformer") {
            for cl in kids_of(sk, "Deformer") {
                let Some(c) = obj(cl) else { continue };
                let Some(&b) = cluster_bone.get(&cl) else { continue };
                let Some(&bi) = bidx.get(&b) else { continue };
                if bind.is_none() { bind = from_fbx(&c.kaf("Transform")); }
                if let Some(tl) = from_fbx(&c.kaf("TransformLink")) {
                    let g0 = global(b, None);
                    for i in 0..3 { for j in 0..4 { bind_err = bind_err.max((g0[i][j] - tl[i][j]).abs() / if j == 3 { 100.0 } else { 1.0 }); } }
                }
                let (ix, ws) = (c.kai("Indexes"), c.kaf("Weights"));
                for (i, wt) in ix.iter().zip(ws.iter()) { if (*i as usize) < nv && *wt > 0.0 { w[*i as usize].push((bi, *wt)); } }
            }
        }
        // مكان الجسم: تحويل موديله بالمشهد (بعض المصدّرات مثل Mixamo تكتب بـTransform معكوس الربط بدل مكان الجسم)
        let _ = bind;
        let gm = match mesh_model { Some(m) => global(m, None), None => ident() };
        let gm = match mesh_model.and_then(|m| obj(m)) {
            Some(n) => { let gt = n.v3("GeometricTranslation", [0.0; 3]); let gr = n.v3("GeometricRotation", [0.0; 3]); let gs = n.v3("GeometricScaling", [1.0; 3]); mul(&mul(&mul(&gm, &tr(gt)), &euler(gr, 0)), &sc(gs)) }
            None => gm,
        };
        // الجسم الي ما بيه أوزان يتبع الموديل الأب إذا عظمة
        if w.iter().all(|x| x.is_empty()) {
            if let Some(mm) = mesh_model { let mut c = mm; loop { if let Some(&bi) = bidx.get(&c) { for x in w.iter_mut() { x.push((bi, 1.0)); } break; } match models[&c].parent { Some(p) => c = p, None => break } } }
        }
        let pos: Vec<[f64; 3]> = (0..nv).map(|i| axes(apply(&gm, [verts[3 * i], verts[3 * i + 1], verts[3 * i + 2]]))).collect();
        // UV
        let uvl = g.kid("LayerElementUV");
        let uv = uvl.map(|l| l.kaf("UV")).unwrap_or_default();
        let uvi = uvl.map(|l| l.kai("UVIndex")).unwrap_or_default();
        let uv_map = uvl.map(|l| l.kstr("MappingInformationType")).unwrap_or_default();
        let uv_ref = uvl.map(|l| l.kstr("ReferenceInformationType")).unwrap_or_default();
        let get_uv = |corner: usize, vert: usize| -> [f64; 2] {
            let k = if uv_map == "ByPolygonVertex" { if uv_ref == "IndexToDirect" { uvi.get(corner).copied().unwrap_or(0) as usize } else { corner } }
                else if uv_ref == "IndexToDirect" { uvi.get(vert).copied().unwrap_or(0) as usize } else { vert };
            [uv.get(2 * k).copied().unwrap_or(0.0), uv.get(2 * k + 1).copied().unwrap_or(0.0)]
        };
        // المواد
        let ml = g.kid("LayerElementMaterial");
        let mats_idx = ml.map(|l| l.kai("Materials")).unwrap_or_default();
        let all_same = ml.map(|l| l.kstr("MappingInformationType") != "ByPolygon").unwrap_or(true);
        let mat_ids: Vec<i64> = mesh_model.map(|m| down.get(&m).map(|v| v.iter().filter(|(c, _)| obj(*c).map_or(false, |o| o.name == "Material")).map(|x| x.0).collect()).unwrap_or_default()).unwrap_or_default();
        let mut tex = vec![]; let mut colors = vec![];
        for mid in mat_ids.iter() {
            let mn = obj(*mid).unwrap();
            let col = mn.v3("DiffuseColor", [0.8, 0.8, 0.8]);
            colors.push(col);
            let tid = down.get(mid).and_then(|v| v.iter().find(|(c, pr)| pr == "DiffuseColor" && obj(*c).map_or(false, |o| o.name == "Texture")).map(|x| x.0))
                .or_else(|| down.get(mid).and_then(|v| v.iter().find(|(c, _)| obj(*c).map_or(false, |o| o.name == "Texture")).map(|x| x.0)));
            let vid = tid.and_then(|t| kids_of(t, "Video").first().copied());
            let mut ti = None;
            if let Some(v) = vid {
                if let Some(&t) = tex_of_video.get(&v) { ti = Some(t); } else if let Some(Some(P::Raw(c))) = obj(v).and_then(|o| o.kid("Content")).map(|c| c.props.first()) {
                    match super::raster::decode_any(c) {
                        Ok(img) => { textures.push(img); ti = Some(textures.len() - 1); tex_of_video.insert(v, textures.len() - 1); }
                        Err(_) => notes.push("صورة ألوان بصيغة ما نقراها (المدعوم PNG وJPG)؛ استعملنا لون المادة".into()),
                    }
                } else if let Some(img) = obj(v).and_then(|o| ["RelativeFilename", "Filename", "FileName"].iter().find_map(|k| { let p = o.kstr(k); let b = p.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase(); if b.is_empty() { return None; } files.iter().find(|(n, _)| n.rsplit('/').next().unwrap_or(n).to_lowercase() == b).and_then(|(_, c)| super::raster::decode_any(c).ok()) })) {
                    textures.push(img); ti = Some(textures.len() - 1); tex_of_video.insert(v, textures.len() - 1);
                } else { notes.push("صورة الألوان مو مدموجة بالملف (لازم تصدير FBX ويا Embed Media)؛ استعملنا لون المادة".into()); }
            }
            tex.push(ti);
        }
        if colors.is_empty() { colors.push([0.8, 0.8, 0.8]); tex.push(None); }
        let mut tris = vec![];
        let (mut start, mut poly) = (0usize, 0usize);
        for i in 0..pvi.len() {
            if pvi[i] < 0 {
                let corners: Vec<(usize, usize)> = (start..=i).map(|c| (c, if c == i { (!pvi[c]) as usize } else { pvi[c] as usize })).collect();
                let mat = if all_same { mats_idx.first().copied().unwrap_or(0) } else { mats_idx.get(poly).copied().unwrap_or(0) } as usize;
                let mat = mat.min(colors.len() - 1);
                for k in 1..corners.len().saturating_sub(1) {
                    let cs = [corners[0], corners[k], corners[k + 1]];
                    if cs.iter().any(|c| c.1 >= nv) { continue; }
                    tris.push(Tri { v: cs.map(|c| c.1), uv: cs.map(|c| get_uv(c.0, c.1)), mat });
                }
                start = i + 1; poly += 1;
            }
        }
        meshes.push(MeshData { pos, w, tris, tex, colors });
    }
    if meshes.is_empty() { return Err("ملف FBX بدون شبكة (جسم) نكدر نرسمها".into()); }
    if bind_err > 0.05 { notes.push(format!("وضع الربط بالملف يختلف شوي عن الهيكل المحسوب (فرق {:.2})؛ ممكن تبين حركة خفيفة بأول إطار", bind_err)); }

    let tks: Vec<Option<i64>> = if nframes > 1 { (0..nframes).map(|f| Some(tmin + (f as f64 / fps * TICK) as i64)).collect() } else { vec![None] };
    let joints: Vec<Vec<[f64; 3]>> = tks.iter().map(|tk| bones.iter().map(|b| axes(apply(&global(*b, *tk), [0.0; 3]))).collect()).collect();
    let names: Vec<String> = bones.iter().map(|b| models[b].name.clone()).collect();
    flatten("FBX (شخصية ثلاثية الأبعاد)", title, Scene3D { names, bparent, joints, fps, meshes, textures, notes })
}

pub(super) struct Tri { pub v: [usize; 3], pub uv: [[f64; 2]; 3], pub mat: usize }
/// جسم 3D: النقاط بمحاور الشاشة (أفقي، لفوك، نحو الكامرة)، وأوزان كل نقطة على العظام.
pub(super) struct MeshData { pub pos: Vec<[f64; 3]>, pub w: Vec<Vec<(usize, f64)>>, pub tris: Vec<Tri>, pub tex: Vec<Option<usize>>, pub colors: Vec<[f64; 3]> }
pub(super) struct Scene3D {
    pub names: Vec<String>, pub bparent: Vec<Option<usize>>,
    /// مكان كل مفصل بكل إطار (إطار واحد = بدون حركة)
    pub joints: Vec<Vec<[f64; 3]>>, pub fps: f64,
    pub meshes: Vec<MeshData>, pub textures: Vec<Rgba>, pub notes: Vec<String>,
}

/// يحوّل شخصية ثلاثية الأبعاد (هيكل + جلد) إلى شخصية ريشة: عظام 2D وأجزاء مرسومة تنثني وياها.
pub(super) fn flatten(format: &'static str, title: &str, sc: Scene3D) -> Result<Imported, String> {
    let Scene3D { names, bparent, joints, fps, meshes, textures, notes } = sc;
    let bones = &names;
    let nframes = joints.len() as u32;
    let mut bchildren: Vec<Vec<usize>> = vec![vec![]; bones.len()];
    for (i, p) in bparent.iter().enumerate() { if let Some(p) = p { bchildren[*p].push(i); } }
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for m in &meshes { for p in &m.pos { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
    let (rx0, rx1, ry0, ry1) = (x0, x1, y0, y1);
    for fr in &joints { for p in fr { x0 = x0.min(p[0]); x1 = x1.max(p[0]); y0 = y0.min(p[1]); y1 = y1.max(p[1]); } }
    // الحركة تسحب الهيكل برا؟ نضيف هامش بحجم الجسم
    let (pad_x, pad_y) = (((x1 - x0) - (rx1 - rx0)).max(0.0), ((y1 - y0) - (ry1 - ry0)).max(0.0));
    let _ = (pad_x, pad_y);
    let (cw, ch) = (1080f64, 1080f64);
    let k = ((cw * 0.86) / (x1 - x0).max(1e-6)).min((ch * 0.86) / (y1 - y0).max(1e-6));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let pr = |p: &[f64; 3]| -> (f32, f32) { ((cw / 2.0 + (p[0] - cx) * k) as f32, (ch / 2.0 - (p[1] - cy) * k) as f32) };

    let tip_of = |fr: &Vec<[f64; 3]>, j: usize| -> Option<(f32, f32)> {
        let p = pr(&fr[j]);
        bchildren[j].iter().map(|c| pr(&fr[*c])).find(|t| (t.0 - p.0).hypot(t.1 - p.1) > 0.5)
    };
    let angles = |fr: &Vec<[f64; 3]>| -> Vec<f32> {
        let mut a = vec![0f32; bones.len()];
        for j in 0..bones.len() {
            let p = pr(&fr[j]);
            let par = bparent[j].map(|q| a[q]);
            a[j] = match tip_of(fr, j) {
                Some(t) => (t.1 - p.1).atan2(t.0 - p.0),
                None => match bparent[j] { Some(q) => { let pp = pr(&fr[q]); if (p.0 - pp.0).hypot(p.1 - pp.1) > 0.5 { (p.1 - pp.1).atan2(p.0 - pp.0) } else { par.unwrap_or(0.0) } } None => -std::f32::consts::FRAC_PI_2 },
            };
        }
        a
    };
    let loc = |fr: &Vec<[f64; 3]>, a: &[f32], j: usize| -> (f32, f32, f32) {
        let p = pr(&fr[j]);
        match bparent[j] {
            None => (p.0, p.1, a[j]),
            Some(q) => { let pp = pr(&fr[q]); let (dx, dy) = (p.0 - pp.0, p.1 - pp.1); let (sn, cs) = (-a[q]).sin_cos(); (dx * cs - dy * sn, dx * sn + dy * cs, a[j] - a[q]) }
        }
    };

    let frames_doc = if nframes > 1 { nframes } else { 48 };
    let mut im = Imported::new(format, title, cw as u32, ch as u32, fps.round().max(1.0) as u32, frames_doc);
    im.notes = notes;
    let f0 = &joints[0];
    let a0 = angles(f0);
    let mut ids = vec![];
    for j in 0..bones.len() {
        let id = im.doc.alloc();
        let (x, y, r) = loc(f0, &a0, j);
        let p = pr(&f0[j]);
        let len = tip_of(f0, j).map(|t| (t.0 - p.0).hypot(t.1 - p.1)).unwrap_or(10.0).max(4.0);
        im.doc.bones.push(Bone::new(id, &names[j], bparent[j].map(|q| ids[q]), x, y, r, len));
        ids.push(id);
    }
    if nframes > 1 {
        let mut prev: Vec<f32> = (0..bones.len()).map(|j| loc(f0, &a0, j).2).collect();
        let mut tx: Vec<Vec<Key>> = vec![vec![]; bones.len()];
        let mut ty = tx.clone(); let mut trr = tx.clone();
        for (f, fr) in joints.iter().enumerate() {
            let a = angles(fr);
            for j in 0..bones.len() {
                let (x, y, mut r) = loc(fr, &a, j);
                while r - prev[j] > std::f32::consts::PI { r -= std::f32::consts::TAU; }
                while r - prev[j] < -std::f32::consts::PI { r += std::f32::consts::TAU; }
                prev[j] = r;
                tx[j].push(key(f as f32, x, Interp::Linear)); ty[j].push(key(f as f32, y, Interp::Linear)); trr[j].push(key(f as f32, r, Interp::Linear));
            }
        }
        for j in 0..bones.len() {
            for (ch, ks) in [(Channel::X, std::mem::take(&mut tx[j])), (Channel::Y, std::mem::take(&mut ty[j])), (Channel::Rot, std::mem::take(&mut trr[j]))] {
                if ks.iter().all(|kk| (kk.value - ks[0].value).abs() < 1e-3) { continue; }
                im.doc.tracks.push(Track { target: Target::Bone(ids[j]), channel: ch, keys: ks });
            }
        }
    }

    // ---------- الأجزاء ----------
    // نقسم الهيكل عند التفرعات (ورك، صدر، كف...) لقطع، ونضم القطع الصغيرة (أصابع، عيون) لأبوها.
    let mut seg = vec![0usize; bones.len()];
    for j in 0..bones.len() {
        // عظام الوجه (فك، شفايف، أجفان) تبقى ويا الراس: فصلها كقطع يطلّع داخل الفم والعين فوق الجلد
        let face = |mut p: usize| { let mut n = 0; loop { let l = names[p].to_lowercase(); if l == "head" || l.ends_with("head") || l.ends_with("head_jnt") || l.starts_with("head_") || bchildren[p].iter().any(|c| { let c = names[*c].to_lowercase(); c.contains("jaw") || c.starts_with("eye") }) { return true; } match bparent[p] { Some(q) if n < 500 => { p = q; n += 1; } _ => return false } } };
        seg[j] = match bparent[j] { None => j, Some(p) => if face(p) { seg[p] } else if bchildren[p].len() >= 2 { j } else { seg[p] } };
    }
    let mut tri_count = vec![0usize; bones.len()];
    let tri_bone = |m: &MeshData, t: &Tri| -> usize {
        let mut acc: HashMap<usize, f64> = HashMap::new();
        for v in t.v { for (b, w) in &m.w[v] { *acc.entry(*b).or_default() += *w; } }
        acc.into_iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|x| x.0).unwrap_or(0)
    };
    let mut assign: Vec<Vec<usize>> = vec![];
    for m in &meshes { let a: Vec<usize> = m.tris.iter().map(|t| tri_bone(m, t)).collect(); for b in &a { tri_count[seg[*b]] += 1; } assign.push(a); }
    let total: usize = tri_count.iter().sum::<usize>().max(1);
    // دمج: القطعة الصغيرة تنضم لقطعة أبوها؛ والجذر الصغير ينضم لأكبر قطعة ابن
    let mut part = seg.clone();
    let root_of = |part: &Vec<usize>, mut j: usize| { let mut n = 0; while part[j] != j && n < 1000 { j = part[j]; n += 1; } j };
    let segs: Vec<usize> = { let mut s: Vec<usize> = seg.iter().copied().collect(); s.sort(); s.dedup(); s };
    let subtree = |j: usize| -> usize { let mut n = 0; let mut st = vec![j]; while let Some(x) = st.pop() { n += 1; st.extend(bchildren[x].iter().copied()); } n };
    for &s in segs.iter().rev() {
        let mut cnt = 0; for j in 0..bones.len() { if root_of(&part, j) == s { cnt += tri_count[j]; } }
        let _ = cnt;
    }
    // عدد المثلثات لكل قطعة بعد كل دمج
    let seg_tris = |part: &Vec<usize>| -> HashMap<usize, usize> {
        let mut h: HashMap<usize, usize> = HashMap::new();
        for j in 0..bones.len() { if tri_count[j] > 0 { *h.entry(root_of(part, j)).or_default() += tri_count[j]; } }
        h
    };
    let min_share = (total as f64 * 0.035) as usize;
    for &s in segs.iter().rev() {
        let st = seg_tris(&part);
        let n = st.get(&s).copied().unwrap_or(0);
        if n >= min_share { continue; }
        match bparent[s] {
            Some(p) => { let rp = root_of(&part, p); part[s] = rp; }
            None => {
                // الجذر: لأكبر قطعة ابن بعدد العظام (الصدر عادة)
                if let Some(c) = bchildren[s].iter().copied().max_by_key(|c| subtree(*c)) { let rc = root_of(&part, c); if rc != s { part[s] = rc; part[rc] = rc; } }
            }
        }
    }
    let part_of = |b: usize| root_of(&part, seg[b]);

    // صور الأجزاء
    let ss = 2.0f64; // دقة مضاعفة للوضوح
    let light = { let l = [0.35f64, 0.55, 1.0]; let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt(); [l[0] / n, l[1] / n, l[2] / n] };
    let mut parts: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    for (mi, a) in assign.iter().enumerate() { for (ti, b) in a.iter().enumerate() { parts.entry(part_of(*b)).or_default().push((mi, ti)); } }
    let mut part_list: Vec<(usize, Vec<(usize, usize)>)> = parts.into_iter().collect();
    // ترتيب بالعمق: الأبعد أول
    let depth_of = |tl: &Vec<(usize, usize)>| -> f64 { let mut s = 0.0f64; let mut n = 0.0f64; for (mi, ti) in tl { for v in meshes[*mi].tris[*ti].v { s += meshes[*mi].pos[v][2]; n += 1.0; } } s / n.max(1.0) };
    part_list.sort_by(|a, b| depth_of(&a.1).partial_cmp(&depth_of(&b.1)).unwrap());
    let sample = |img: &Rgba, u: f64, v: f64| -> [f64; 4] {
        let (w, h) = (img.w as usize, img.h as usize);
        let fx = (u - u.floor()) * w as f64 - 0.5; let fy = (1.0 - (v - v.floor())) * h as f64 - 0.5;
        let (ix, iy) = (fx.floor(), fy.floor()); let (tx, ty) = (fx - ix, fy - iy);
        let px = |x: i64, y: i64| { let x = x.rem_euclid(w as i64) as usize; let y = y.clamp(0, h as i64 - 1) as usize; let o = (y * w + x) * 4; [img.px[o] as f64, img.px[o + 1] as f64, img.px[o + 2] as f64, img.px[o + 3] as f64] };
        let (a, b, c, d) = (px(ix as i64, iy as i64), px(ix as i64 + 1, iy as i64), px(ix as i64, iy as i64 + 1), px(ix as i64 + 1, iy as i64 + 1));
        let mut o = [0.0; 4];
        for i in 0..4 { o[i] = (a[i] * (1.0 - tx) + b[i] * tx) * (1.0 - ty) + (c[i] * (1.0 - tx) + d[i] * tx) * ty; }
        o
    };
    // اتجاه السطح عند كل نقطة (معدل المثلثات حولها) حتى التظليل يطلع ناعم مو مربعات
    let vnorm: Vec<Vec<[f64; 3]>> = meshes.iter().map(|m| {
        let mut a = vec![[0.0f64; 3]; m.pos.len()];
        for t in &m.tris {
            let p = t.v.map(|v| m.pos[v]);
            let e = |i: usize| [p[i][0] - p[0][0], p[i][1] - p[0][1], p[i][2] - p[0][2]];
            let (e1, e2) = (e(1), e(2));
            let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
            for v in t.v { for k in 0..3 { a[v][k] += n[k]; } }
        }
        a
    }).collect();
    let mut part_names: HashMap<usize, usize> = HashMap::new();
    for (pi, (pb, tl)) in part_list.iter().enumerate() {
        // حدود الجزء
        let (mut bx0, mut bx1, mut by0, mut by1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let mut verts: Vec<(usize, usize)> = vec![];
        for (mi, ti) in tl { for v in meshes[*mi].tris[*ti].v { let p = pr(&meshes[*mi].pos[v]); bx0 = bx0.min(p.0); bx1 = bx1.max(p.0); by0 = by0.min(p.1); by1 = by1.max(p.1); verts.push((*mi, v)); } }
        verts.sort(); verts.dedup();
        let (bx0, by0) = (bx0 - 2.0, by0 - 2.0);
        let (bw, bh) = ((bx1 + 2.0 - bx0).max(2.0), (by1 + 2.0 - by0).max(2.0));
        let (iw, ih) = ((bw as f64 * ss).ceil() as usize, (bh as f64 * ss).ceil() as usize);
        if iw * ih > 40_000_000 { continue; }
        let mut img = vec![0u8; iw * ih * 4];
        let mut zb = vec![f64::MIN; iw * ih];
        for (mi, ti) in tl {
            let m = &meshes[*mi]; let t = &m.tris[*ti];
            let p3 = t.v.map(|v| m.pos[v]);
            let p2 = p3.map(|p| { let q = pr(&p); ((q.0 - bx0) as f64 * ss, (q.1 - by0) as f64 * ss) });
            let nv = t.v.map(|v| vnorm[*mi][v]);
            // ظهر السطح (داخل الفم والجفن) ما يغلب الوجه الي كدامه إذا متلاصقين
            let back = { let e = |i: usize| (p3[i][0] - p3[0][0], p3[i][1] - p3[0][1]); let (a, b) = (e(1), e(2)); if a.0 * b.1 - a.1 * b.0 < 0.0 { (ry1 - ry0) * 0.03 } else { 0.0 } };
            let area = (p2[1].0 - p2[0].0) * (p2[2].1 - p2[0].1) - (p2[2].0 - p2[0].0) * (p2[1].1 - p2[0].1);
            if area.abs() < 1e-9 { continue; }
            let minx = p2.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let maxx = (p2.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(iw.saturating_sub(1));
            let miny = p2.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
            let maxy = (p2.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(ih.saturating_sub(1));
            let tex = m.tex.get(t.mat).copied().flatten().map(|i| &textures[i]);
            let col = m.colors[t.mat.min(m.colors.len() - 1)];
            for y in miny..=maxy { for x in minx..=maxx {
                let (qx, qy) = (x as f64 + 0.5, y as f64 + 0.5);
                let w0 = ((p2[1].0 - qx) * (p2[2].1 - qy) - (p2[2].0 - qx) * (p2[1].1 - qy)) / area;
                let w1 = ((p2[2].0 - qx) * (p2[0].1 - qy) - (p2[0].0 - qx) * (p2[2].1 - qy)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 { continue; }
                let z = w0 * p3[0][2] + w1 * p3[1][2] + w2 * p3[2][2] - back;
                let o = y * iw + x;
                if z <= zb[o] { continue; }
                let c = match tex {
                    Some(tx) => { let u = w0 * t.uv[0][0] + w1 * t.uv[1][0] + w2 * t.uv[2][0]; let v = w0 * t.uv[0][1] + w1 * t.uv[1][1] + w2 * t.uv[2][1]; sample(tx, u, v) }
                    None => [col[0] * 255.0, col[1] * 255.0, col[2] * 255.0, 255.0],
                };
                if c[3] < 128.0 { continue; }
                let mut n = [0, 1, 2].map(|k| w0 * nv[0][k] + w1 * nv[1][k] + w2 * nv[2][k]);
                let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
                if n[2] < 0.0 { n = n.map(|x| -x); }
                let shade = 0.72 + 0.28 * ((n[0] * light[0] + n[1] * light[1] + n[2] * light[2]) / nl).max(0.0);
                zb[o] = z;
                img[o * 4] = (c[0] * shade).min(255.0) as u8; img[o * 4 + 1] = (c[1] * shade).min(255.0) as u8; img[o * 4 + 2] = (c[2] * shade).min(255.0) as u8; img[o * 4 + 3] = 255;
            } }
        }
        let rgba = Rgba { w: iw as u32, h: ih as u32, px: img };
        let pname = names[*pb].clone();
        let aid = im.add_png(&format!("{pname}.png"), iw as u32, ih as u32, encode_png(&rgba));
        // شبكة التشويه وأوزانها من أقرب نقاط الجسم
        let cell = 14.0f32;
        let cols = ((bw / cell).ceil() as u32).clamp(1, 64);
        let rows = ((bh / cell).ceil() as u32).clamp(1, 96);
        let vp: Vec<((f32, f32), &Vec<(usize, f64)>)> = verts.iter().map(|(mi, v)| (pr(&meshes[*mi].pos[*v]), &meshes[*mi].w[*v])).collect();
        let mut rest = vec![]; let mut skin = vec![];
        for r in 0..=rows { for c in 0..=cols {
            let (gx, gy) = (bx0 + bw * c as f32 / cols as f32, by0 + bh * r as f32 / rows as f32);
            rest.push([gx, gy]);
            // أقرب 4 نقاط
            let mut best: [(f32, usize); 4] = [(f32::MAX, usize::MAX); 4];
            for (i, (p, _)) in vp.iter().enumerate() {
                let d = (p.0 - gx).powi(2) + (p.1 - gy).powi(2);
                if d < best[3].0 { best[3] = (d, i); best.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap()); }
            }
            let mut acc: HashMap<usize, f32> = HashMap::new();
            for (d, i) in best { if i == usize::MAX { continue; } let wi = 1.0 / (d.sqrt() + 1.0); for (b, w) in vp[i].1 { *acc.entry(*b).or_default() += wi * *w as f32; } }
            let mut pairs: Vec<(usize, f32)> = acc.into_iter().collect();
            pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap()); pairs.truncate(4);
            let sum: f32 = pairs.iter().map(|x| x.1).sum::<f32>().max(1e-6);
            skin.push(SkinW::from_pairs(pairs.into_iter().map(|(b, w)| (ids[b], w / sum)).collect()));
        } }
        let lid = im.doc.alloc();
        let mut l = Layer::new_draw(lid, &pname);
        l.kind = LayerKind::Image; l.cells.clear();
        l.image = Some(ImagePart { asset: aid, regions: vec![[0.0, 0.0, iw as f32, ih as f32]], region: 0, x: bx0 + bw / 2.0, y: by0 + bh / 2.0, rot: 0.0, sx: 1.0 / ss as f32, sy: 1.0 / ss as f32,
            mesh: Some(ImageMesh { cols, rows, rest, skin, rigid: vec![] }) });
        im.doc.layers.push(l);
        part_names.insert(*pb, pi);
    }
    // ترتيب الأجزاء بالعمق بكل إطار (إذا الحركة تبدّل مين كدام مين)
    if nframes > 1 && part_list.len() > 1 {
        let base = im.doc.layers.len() - part_list.len();
        let pj: Vec<usize> = part_list.iter().map(|(pb, _)| *pb).collect();
        let mut prev_rank: Vec<i32> = (0..pj.len() as i32).collect();
        let mut zkeys: Vec<Vec<Key>> = vec![vec![]; pj.len()];
        let rest_depth: Vec<f64> = part_list.iter().map(|(_, tl)| depth_of(tl)).collect();
        for (f, fr) in joints.iter().enumerate() {
            // عمق الجزء = عمقه بالراحة + حركة مفاصله بالعمق
            let d: Vec<f64> = pj.iter().enumerate().map(|(i, pb)| {
                let js: Vec<usize> = (0..bones.len()).filter(|b| part_of(*b) == *pb).collect();
                let dz: f64 = js.iter().map(|b| fr[*b][2] - joints[0][*b][2]).sum::<f64>() / js.len().max(1) as f64;
                rest_depth[i] + dz
            }).collect();
            let mut ord: Vec<usize> = (0..pj.len()).collect();
            ord.sort_by(|a, b| d[*a].partial_cmp(&d[*b]).unwrap());
            let mut rank = vec![0i32; pj.len()];
            for (r, i) in ord.iter().enumerate() { rank[*i] = r as i32; }
            for i in 0..pj.len() { if f == 0 || rank[i] != prev_rank[i] { zkeys[i].push(key(f as f32, (rank[i] - i as i32) as f32, Interp::Step)); } }
            prev_rank = rank;
        }
        for (i, ks) in zkeys.into_iter().enumerate() {
            if ks.iter().all(|kk| kk.value == 0.0) { continue; }
            let lid = im.doc.layers[base + i].id;
            im.doc.tracks.push(Track { target: Target::Layer(lid), channel: Channel::Z, keys: ks });
        }
    }
    let ntris: usize = meshes.iter().map(|m| m.tris.len()).sum();
    im.notes.push(format!("{} عظمة، {} مثلث، {} جزء بصور{}، {}", bones.len(), ntris, part_list.len(), if textures.is_empty() { " بلون المادة" } else { " بألوانها الأصلية" },
        if nframes > 1 { format!("{} إطار حركة", nframes) } else { "بدون حركة بالملف (حرّكها بالعظام)".into() }));
    im.notes.push("منظر من الكدام: كل جزء صورة مسطحة تنثني بشبكة مع العظام؛ دوران الجسم بالعمق ما يبين كحجم".into());
    Ok(im)
}
