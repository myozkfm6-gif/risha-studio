//! قراءة مجسمات من ملفات بلندر (‎.blend) من 3.x إلى 5.x. قراءة بيانات بس، ما يتشغل أي سكربت.
//! ينقرا: الشبكات ومواقعها، المرآة، الخامات وصورها المدموجة، الهيكل وأوزانه. ما ينقرا: الحركة وباقي المعدّلات.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::HashMap;
use std::io::Read;

pub struct Part {
    pub name: String,
    pub mesh: Mesh,
    pub visible: bool,
    /// وزن كل رأس لكل عظم
    pub groups: Vec<(String, Vec<f32>)>,
}
/// عظم: اسمه، رأسه، أبوه
pub type Bones = Vec<(String, V3, Option<usize>)>;

const LIMIT: usize = 200 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Block<'a> {
    code: [u8; 4],
    old: u64,
    sdna: usize,
    data: &'a [u8],
}

struct Field {
    off: usize,
    len: usize,
}

struct Dna {
    types: Vec<String>,
    structs: Vec<(usize, HashMap<String, Field>)>,
}

fn u32at(d: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?)) }
fn u64at(d: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(d.get(i..i + 8)?.try_into().ok()?)) }
fn u16at(d: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?)) }
fn f32at(d: &[u8], i: usize) -> Option<f32> { u32at(d, i).map(f32::from_bits) }

fn parse_dna(d: &[u8]) -> Option<Dna> {
    let mut p = 8;
    let strings = |p: &mut usize| -> Option<Vec<String>> {
        let n = u32at(d, *p)? as usize;
        *p += 4;
        let mut out = Vec::new();
        for _ in 0..n.min(100_000) {
            let e = d.get(*p..)?.iter().position(|&c| c == 0)?;
            out.push(String::from_utf8_lossy(&d[*p..*p + e]).into_owned());
            *p += e + 1;
        }
        *p = p.div_ceil(4) * 4;
        Some(out)
    };
    let names = strings(&mut p)?;
    p += 4;
    let types = strings(&mut p)?;
    p += 4;
    let lens: Vec<usize> = (0..types.len()).map(|i| u16at(d, p + i * 2).map(|v| v as usize)).collect::<Option<_>>()?;
    p = (p + 2 * types.len()).div_ceil(4) * 4 + 4;
    let ns = u32at(d, p)?;
    p += 4;
    let mut structs = Vec::new();
    for _ in 0..ns.min(100_000) {
        let ty = u16at(d, p)? as usize;
        let nf = u16at(d, p + 2)?;
        p += 4;
        let mut off = 0;
        let mut fields = HashMap::new();
        for _ in 0..nf {
            let (ft, fname) = (u16at(d, p)? as usize, names.get(u16at(d, p + 2)? as usize)?);
            p += 4;
            let count: usize = fname.split('[').skip(1).filter_map(|x| x.trim_end_matches(']').parse::<usize>().ok()).product::<usize>().max(1);
            let pointer = fname.starts_with('*') || fname.starts_with("(*");
            let len = (if pointer { 8 } else { *lens.get(ft)? }).checked_mul(count)?;
            let key = fname.trim_start_matches(['*', '(']).split(['[', ')']).next()?.to_string();
            fields.insert(key, Field { off, len });
            off += len;
        }
        structs.push((ty, fields));
    }
    Some(Dna { types, structs })
}

struct File {
    dna: Dna,
}

impl<'a> File {
    fn kind(&self, b: &Block) -> &str {
        self.dna.structs.get(b.sdna).and_then(|s| self.dna.types.get(s.0)).map_or("", String::as_str)
    }
    /// حجم عنصر من هيكل بالاسم
    fn size(&self, name: &str) -> Option<usize> {
        self.dna.structs.iter().find(|s| self.dna.types.get(s.0).is_some_and(|t| t == name))
            .map(|s| s.1.values().map(|f| f.off + f.len).max().unwrap_or(0))
    }
    fn field(&self, st: &str, name: &str) -> Option<&Field> {
        self.dna.structs.iter().find(|s| self.dna.types.get(s.0).is_some_and(|t| t == st))?.1.get(name)
    }
    fn bytes(&self, data: &'a [u8], st: &str, name: &str) -> Option<&'a [u8]> {
        let f = self.field(st, name)?;
        data.get(f.off..f.off + f.len)
    }
    fn int(&self, data: &'a [u8], st: &str, name: &str) -> i64 {
        match self.bytes(data, st, name) {
            Some(b) if b.len() == 1 => b[0] as i64,
            Some(b) if b.len() == 2 => i16::from_le_bytes([b[0], b[1]]) as i64,
            Some(b) if b.len() == 4 => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as i64,
            Some(b) if b.len() == 8 => i64::from_le_bytes(b.try_into().unwrap()),
            _ => 0,
        }
    }
    fn ptr(&self, data: &'a [u8], st: &str, name: &str) -> u64 {
        self.bytes(data, st, name).and_then(|b| u64at(b, 0)).unwrap_or(0)
    }
    fn vec3(&self, data: &'a [u8], st: &str, name: &str, d: f32) -> V3 {
        let b = self.bytes(data, st, name);
        [0, 1, 2].map(|i| b.and_then(|b| f32at(b, i * 4)).unwrap_or(d))
    }
}

fn blocks(d: &[u8]) -> Option<Vec<Block<'_>>> {
    if d.get(..7)? != b"BLENDER" {
        return None;
    }
    let new = d.get(7..9)? == b"17";
    if !new && d[7] != b'-' {
        return None; // ملفات 32 بت غير مدعومة
    }
    let mut at = if new { 17 } else { 12 };
    let mut out = Vec::new();
    while at + 24 <= d.len() {
        let code: [u8; 4] = d[at..at + 4].try_into().ok()?;
        if &code == b"ENDB" {
            break;
        }
        let (sdna, old, size, head) = if new {
            (u32at(d, at + 4)?, u64at(d, at + 8)?, u64at(d, at + 16)?, 32)
        } else {
            (u32at(d, at + 16)?, u64at(d, at + 8)?, u32at(d, at + 4)? as u64, 24)
        };
        let start = at + head;
        let end = start.checked_add(usize::try_from(size).ok()?)?;
        out.push(Block { code, old, sdna: sdna as usize, data: d.get(start..end)? });
        at = end;
    }
    Some(out)
}

/// بيانات كتلة ID ويا كتلها الفرعية (المؤشرات محلية لكل كتلة)
struct Id<'a> {
    main: Block<'a>,
    parts: HashMap<u64, &'a [u8]>,
}

fn unzstd(data: &[u8]) -> Result<Vec<u8>, String> {
    let bad = || "فك ضغط الملف فشل".to_string();
    let mut rest = data;
    let mut out = Vec::new();
    while rest.len() >= 4 {
        let magic = u32at(rest, 0).ok_or_else(bad)?;
        // إطارات التخطي (بلندر يحط بيها فهرس)
        if magic & 0xFFFF_FFF0 == 0x184D_2A50 {
            let n = u32at(rest, 4).ok_or_else(bad)? as usize;
            rest = rest.get(8 + n..).ok_or_else(bad)?;
            continue;
        }
        let dec = ruzstd::decoding::StreamingDecoder::new(&mut rest).map_err(|_| bad())?;
        dec.take((LIMIT - out.len()) as u64 + 1).read_to_end(&mut out).map_err(|_| bad())?;
        if out.len() > LIMIT {
            return Err("الملف أكبر من طاقة التلفون".into());
        }
    }
    Ok(out)
}

/// يقطع مضلع لمثلثات (قص الآذان) حتى الأشكال المقعرة تطلع صح
pub(crate) fn triangulate(pos: &[V3], poly: &[u32], out: &mut Vec<[u32; 3]>) {
    let mut ring: Vec<u32> = poly.to_vec();
    let mut n = [0.0; 3];
    for i in 0..ring.len() {
        n = add(n, cross(pos[ring[i] as usize], pos[ring[(i + 1) % ring.len()] as usize]));
    }
    let n = norm(n);
    while ring.len() > 3 {
        let len = ring.len();
        let ear = (0..len).find(|&i| {
            let [a, b, c] = [(i + len - 1) % len, i, (i + 1) % len].map(|k| pos[ring[k] as usize]);
            if dot(cross(sub(b, a), sub(c, a)), n) <= 0.0 {
                return false;
            }
            (0..len).filter(|&k| k != i && k != (i + 1) % len && k != (i + len - 1) % len).all(|k| {
                let p = pos[ring[k] as usize];
                [(a, b), (b, c), (c, a)].iter().any(|&(u, v)| dot(cross(sub(v, u), sub(p, u)), n) < 0.0)
            })
        }).unwrap_or(0);
        out.push([ring[(ear + len - 1) % len], ring[ear], ring[(ear + 1) % len]]);
        ring.remove(ear);
    }
    if ring.len() == 3 {
        out.push([ring[0], ring[1], ring[2]]);
    }
}

impl<'a> File {
    /// طبقة بيانات بالاسم من CustomData (3.x / 4.x)
    fn layer(&self, id: &Id<'a>, data: &str, name: &str) -> Option<&'a [u8]> {
        let cd = self.bytes(id.main.data, "Mesh", data)?;
        let list = id.parts.get(&self.ptr(cd, "CustomData", "layers"))?;
        let size = self.size("CustomDataLayer")?;
        for layer in list.chunks_exact(size) {
            let text = self.bytes(layer, "CustomDataLayer", "name")?;
            if text.split(|&c| c == 0).next() == Some(name.as_bytes()) {
                return id.parts.get(&self.ptr(layer, "CustomDataLayer", "data")).copied();
            }
        }
        None
    }
    /// خاصية بالاسم من AttributeStorage (5.x)
    fn attribute(&self, id: &Id<'a>, name: &str) -> Option<&'a [u8]> {
        let st = self.bytes(id.main.data, "Mesh", "attribute_storage")?;
        let list = id.parts.get(&self.ptr(st, "AttributeStorage", "dna_attributes"))?;
        let size = self.size("Attribute")?;
        for a in list.chunks_exact(size) {
            let text = id.parts.get(&self.ptr(a, "Attribute", "name"))?;
            if text.split(|&c| c == 0).next() == Some(name.as_bytes()) {
                let arr = id.parts.get(&self.ptr(a, "Attribute", "data"))?;
                return id.parts.get(&self.ptr(arr, "AttributeArray", "data")).copied();
            }
        }
        None
    }

    /// (مواقع، مضلعات) لشبكة
    fn geometry(&self, id: &Id<'a>) -> Option<(Vec<V3>, Vec<(usize, Vec<u32>)>)> {
        let main = id.main.data;
        let count = |new: &str, old: &str| {
            let n = self.int(main, "Mesh", new);
            (if n > 0 { n } else { self.int(main, "Mesh", old) }).max(0) as usize
        };
        let nv = count("verts_num", "totvert");
        let nf = count("faces_num", "totpoly");
        let nc = count("corners_num", "totloop");
        if nv == 0 || nf == 0 || nv > 2_000_000 || nc > 8_000_000 || nf > nc {
            return None;
        }
        let (positions, step) = match self.attribute(id, "position").or_else(|| self.layer(id, "vdata", "position")) {
            Some(p) => (p, 12),
            None => (*id.parts.get(&self.ptr(main, "Mesh", "mvert"))?, self.size("MVert")?),
        };
        let pos: Vec<V3> = (0..nv).map(|i| Some([f32at(positions, i * step)?, f32at(positions, i * step + 4)?, f32at(positions, i * step + 8)?])).collect::<Option<_>>()?;
        let corners: Vec<u32> = match self.attribute(id, ".corner_vert").or_else(|| self.layer(id, "ldata", ".corner_vert")) {
            Some(c) => (0..nc).map(|i| u32at(c, i * 4)).collect::<Option<_>>()?,
            None => {
                let l = id.parts.get(&self.ptr(main, "Mesh", "mloop"))?;
                let size = self.size("MLoop")?;
                (0..nc).map(|i| u32at(l, i * size)).collect::<Option<_>>()?
            }
        };
        if corners.iter().any(|&v| v as usize >= nv) {
            return None;
        }
        let offsets = [("face_offset_indices"), ("poly_offset_indices")].iter()
            .find_map(|f| id.parts.get(&self.ptr(main, "Mesh", f)).copied());
        let mut faces = Vec::with_capacity(nf);
        match offsets {
            Some(o) => {
                for f in 0..nf {
                    let (a, b) = (u32at(o, f * 4)? as usize, u32at(o, f * 4 + 4)? as usize);
                    faces.push((a, corners.get(a..b)?.to_vec()));
                }
            }
            None => {
                let p = id.parts.get(&self.ptr(main, "Mesh", "mpoly"))?;
                let size = self.size("MPoly")?;
                for f in 0..nf {
                    let d = p.get(f * size..(f + 1) * size)?;
                    let start = self.int(d, "MPoly", "loopstart") as usize;
                    let len = self.int(d, "MPoly", "totloop") as usize;
                    faces.push((start, corners.get(start..start.checked_add(len)?)?.to_vec()));
                }
            }
        }
        Some((pos, faces))
    }

    /// مستويات المرآة من معدّلات المجسم: (نقطة، عمودي) بفضاء العالم
    fn mirrors(&self, objects: &HashMap<u64, &Id<'a>>, obj: &Id<'a>) -> Vec<(V3, V3)> {
        let mut out = Vec::new();
        let Some(list) = self.bytes(obj.main.data, "Object", "modifiers") else { return out };
        let mut at = self.ptr(list, "ListBase", "first");
        for _ in 0..64 {
            let Some(m) = obj.parts.get(&at).copied() else { break };
            let Some(base) = self.bytes(m, "MirrorModifierData", "modifier").or(Some(m)) else { break };
            // النوع 5 = مرآة
            if self.int(base, "ModifierData", "type") == 5 {
                let flag = self.int(m, "MirrorModifierData", "flag");
                // المرآة حول المجسم نفسه أو حول مجسم ثاني
                let around = objects.get(&self.ptr(m, "MirrorModifierData", "mirror_ob")).copied().unwrap_or(obj);
                let c = self.place(objects, around, [0.0; 3]);
                for axis in (0..3).filter(|a| flag & (8 << a) != 0) {
                    let mut e = [0.0; 3];
                    e[axis] = 1.0;
                    out.push((c, norm(sub(self.place(objects, around, e), c))));
                }
            }
            at = self.ptr(base, "ModifierData", "next");
        }
        out
    }

    /// تحويل نقطة من فضاء المجسم للعالم (ويا الأب)
    fn place(&self, objects: &HashMap<u64, &Id<'a>>, obj: &Id<'a>, mut p: V3) -> V3 {
        let mut at = Some(obj);
        for _ in 0..16 {
            let Some(o) = at else { break };
            let d = o.main.data;
            let s = self.vec3(d, "Object", if self.field("Object", "size").is_some() { "size" } else { "scale" }, 1.0);
            let r = self.vec3(d, "Object", "rot", 0.0);
            let t = self.vec3(d, "Object", "loc", 0.0);
            p = [p[0] * s[0], p[1] * s[1], p[2] * s[2]];
            // ترتيب الدوران حسب نوعه، أو رباعي
            let mode = self.int(d, "Object", "rotmode");
            let quat: Vec<f32> = self.bytes(d, "Object", "quat").map_or(vec![], |b| (0..4).filter_map(|i| f32at(b, i * 4)).collect());
            if mode == 0 && quat.len() == 4 {
                p = crate::readers::ap(&crate::readers::quat_wxyz([quat[0], quat[1], quat[2], quat[3]]), p);
            } else if mode < 0 {
                let a = self.vec3(d, "Object", "rotAxis", 0.0);
                let angle = self.bytes(d, "Object", "rotAngle").and_then(|b| f32at(b, 0)).unwrap_or(0.0);
                p = crate::readers::ap(&crate::readers::spin(a, angle), p);
            } else {
                for k in match mode { 2 => [0, 2, 1], 3 => [1, 0, 2], 4 => [1, 2, 0], 5 => [2, 0, 1], 6 => [2, 1, 0], _ => [0, 1, 2] } {
                    let mut axis = [0.0; 3];
                    axis[k] = 1.0;
                    p = rotate(p, axis, r[k]);
                }
            }
            p = add(p, t);
            let parent = self.ptr(d, "Object", "parent");
            at = (parent != 0).then(|| objects.get(&parent).copied()).flatten();
            if at.is_some() {
                if let Some(inv) = self.bytes(d, "Object", "parentinv") {
                    let m: Vec<f32> = (0..16).filter_map(|i| f32at(inv, i * 4)).collect();
                    if m.len() == 16 {
                        p = [0, 1, 2].map(|k| m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k]);
                    }
                }
            }
        }
        p
    }
}

impl<'a> File {
    /// عناصر قائمة بلندر المربوطة
    fn list(&self, id: &Id<'a>, head: Option<&'a [u8]>, st: &str) -> Vec<(u64, &'a [u8])> {
        let mut out = Vec::new();
        let mut at = head.map_or(0, |h| self.ptr(h, "ListBase", "first"));
        while let (Some(d), true) = (id.parts.get(&at).copied(), out.len() < 20_000) {
            out.push((at, d));
            at = self.ptr(d, st, "next");
        }
        out
    }
    fn text(&self, d: &'a [u8], st: &str, name: &str) -> String {
        self.bytes(d, st, name).map_or(String::new(), |b| String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or_default()).into_owned())
    }
    fn id_name(&self, d: &'a [u8]) -> String {
        self.text(d, "ID", "name").get(2..).unwrap_or("").to_string()
    }
    /// مؤشرات مصفوفة (خامات المجسم)
    fn ptrs(&self, id: &Id<'a>, st: &str, n: usize) -> Vec<u64> {
        id.parts.get(&self.ptr(id.main.data, st, "mat")).map_or(vec![], |b| (0..n.min(256)).filter_map(|i| u64at(b, i * 8)).collect())
    }
    /// رقم خامة كل وجه
    fn face_mats(&self, id: &Id<'a>, n: usize) -> Vec<u32> {
        if let Some(b) = self.attribute(id, "material_index").or_else(|| self.layer(id, "pdata", "material_index")) {
            return (0..n).map(|i| u32at(b, i * 4).unwrap_or(0)).collect();
        }
        let (Some(b), Some(size)) = (id.parts.get(&self.ptr(id.main.data, "Mesh", "mpoly")), self.size("MPoly")) else { return vec![0; n] };
        (0..n).map(|i| b.get(i * size..(i + 1) * size).map_or(0, |d| self.int(d, "MPoly", "mat_nr").max(0) as u32)).collect()
    }
    /// أول خريطة نسيج: (البيانات، حجم العنصر)
    fn uv(&self, id: &Id<'a>, corners: usize) -> Option<(&'a [u8], usize)> {
        if let Some(st) = self.bytes(id.main.data, "Mesh", "attribute_storage") {
            if let (Some(list), Some(size)) = (id.parts.get(&self.ptr(st, "AttributeStorage", "dna_attributes")), self.size("Attribute")) {
                for a in list.chunks_exact(size).filter(|a| self.int(a, "Attribute", "domain") == 3) {
                    let hidden = id.parts.get(&self.ptr(a, "Attribute", "name")).is_none_or(|t| t.first() == Some(&b'.'));
                    let data = id.parts.get(&self.ptr(a, "Attribute", "data")).and_then(|arr| id.parts.get(&self.ptr(arr, "AttributeArray", "data")).copied());
                    if let Some(d) = data.filter(|d| !hidden && d.len() == corners * 8) {
                        return Some((d, 8));
                    }
                }
            }
        }
        let cd = self.bytes(id.main.data, "Mesh", "ldata")?;
        let list = id.parts.get(&self.ptr(cd, "CustomData", "layers"))?;
        list.chunks_exact(self.size("CustomDataLayer")?).find_map(|l| {
            let step = match self.int(l, "CustomDataLayer", "type") { 49 => 8, 16 => 12, _ => return None };
            let d = id.parts.get(&self.ptr(l, "CustomDataLayer", "data")).copied()?;
            (d.len() >= corners * step && self.bytes(l, "CustomDataLayer", "name")?.first() != Some(&b'.')).then_some((d, step))
        })
    }
    /// أوزان الرؤوس بأسماء مجموعاتها
    fn weights(&self, obj: &Id<'a>, id: &Id<'a>, n: usize) -> Vec<(String, Vec<f32>)> {
        let mut names = self.list(id, self.bytes(id.main.data, "Mesh", "vertex_group_names"), "bDeformGroup");
        if names.is_empty() {
            names = self.list(obj, self.bytes(obj.main.data, "Object", "defbase"), "bDeformGroup");
        }
        let dv = self.bytes(id.main.data, "Mesh", "vdata").and_then(|cd| id.parts.get(&self.ptr(cd, "CustomData", "layers"))).and_then(|l| l.chunks_exact(self.size("CustomDataLayer")?).find(|l| self.int(l, "CustomDataLayer", "type") == 2).and_then(|l| id.parts.get(&self.ptr(l, "CustomDataLayer", "data")).copied()))
            .or_else(|| id.parts.get(&self.ptr(id.main.data, "Mesh", "dvert")).copied());
        let (Some(dv), Some(size)) = (dv, self.size("MDeformVert")) else { return vec![] };
        let mut out: Vec<(String, Vec<f32>)> = names.iter().take(1024).map(|g| (self.text(g.1, "bDeformGroup", "name"), Vec::new())).collect();
        for (i, v) in dv.chunks_exact(size.max(1)).take(n).enumerate() {
            let Some(w) = id.parts.get(&self.ptr(v, "MDeformVert", "dw")) else { continue };
            for w in w.chunks_exact(8).take(self.int(v, "MDeformVert", "totweight").max(0) as usize) {
                if let (Some(g), Some(x)) = (u32at(w, 0).and_then(|g| out.get_mut(g as usize)), f32at(w, 4)) {
                    g.1.resize(n, 0.0);
                    g.1[i] = x;
                }
            }
        }
        out.retain(|g| !g.1.is_empty());
        out
    }
    /// لون الخامة وصورتها من عقدها (أو لون العرض إذا ما بيها عقد)
    fn material(&self, id: &Id<'a>, images: &HashMap<u64, &Id<'a>>, pics: &mut Vec<crate::readers::Img>, seen: &mut HashMap<u64, Option<usize>>) -> crate::readers::Mat {
        let d = id.main.data;
        let num = |n: &str, x: f32| self.bytes(d, "Material", n).and_then(|b| f32at(b, 0)).unwrap_or(x);
        let tone = |c: V3| c.map(crate::readers::srgb);
        let mut m = crate::readers::Mat::new(&self.id_name(d), tone([num("r", 0.8), num("g", 0.8), num("b", 0.8)]));
        m.metal = num("metallic", 0.0);
        m.rough = num("roughness", 0.5);
        let Some(tree) = id.parts.get(&self.ptr(d, "Material", "nodetree")).copied() else { return m };
        let nodes = self.list(id, self.bytes(tree, "bNodeTree", "nodes"), "bNode");
        let links = self.list(id, self.bytes(tree, "bNodeTree", "links"), "bNodeLink");
        let kind = |n: &'a [u8]| self.text(n, "bNode", "idname");
        let shader = nodes.iter().find(|n| kind(n.1) == "ShaderNodeBsdfPrincipled").or_else(|| nodes.iter().find(|n| ["ShaderNodeBsdfDiffuse", "ShaderNodeEmission", "ShaderNodeBsdfGlossy"].contains(&kind(n.1).as_str())));
        let Some(&(_, shader)) = shader else { return m };
        for (at, s) in self.list(id, self.bytes(shader, "bNode", "inputs"), "bNodeSocket") {
            let name = self.text(s, "bNodeSocket", "name");
            let value = id.parts.get(&self.ptr(s, "bNodeSocket", "default_value")).copied();
            let one = value.and_then(|v| self.bytes(v, "bNodeSocketValueFloat", "value")).and_then(|b| f32at(b, 0));
            let rgb = value.and_then(|v| self.bytes(v, "bNodeSocketValueRGBA", "value")).and_then(|b| Some([f32at(b, 0)?, f32at(b, 4)?, f32at(b, 8)?]));
            match name.as_str() {
                "Base Color" | "Color" => {
                    if let Some(c) = rgb {
                        m.color = tone(c);
                    }
                    // الصورة ممكن تكون ورا عقدة ثانية (ألوان، مزج): نمشي للخلف
                    let (mut socket, mut steps) = (Some(at), 0);
                    while let (Some(s), true) = (socket, steps < 8) {
                        steps += 1;
                        let Some(from) = links.iter().find(|l| self.ptr(l.1, "bNodeLink", "tosock") == s).map(|l| self.ptr(l.1, "bNodeLink", "fromnode")) else { break };
                        let Some(&(_, n)) = nodes.iter().find(|n| n.0 == from) else { break };
                        if kind(n) == "ShaderNodeTexImage" {
                            let key = self.ptr(n, "bNode", "id");
                            m.image = *seen.entry(key).or_insert_with(|| {
                                let im = images.get(&key)?;
                                let pf = self.list(im, self.bytes(im.main.data, "Image", "packedfiles"), "ImagePackedFile").first().map(|p| self.ptr(p.1, "ImagePackedFile", "packedfile")).unwrap_or_else(|| self.ptr(im.main.data, "Image", "packedfile"));
                                pics.push(crate::readers::decode_image(im.parts.get(&self.ptr(im.parts.get(&pf)?, "PackedFile", "data"))?)?);
                                Some(pics.len() - 1)
                            });
                            if m.image.is_some() {
                                m.color = [1.0; 3];
                            }
                            break;
                        }
                        socket = self.list(id, self.bytes(n, "bNode", "inputs"), "bNodeSocket").into_iter().map(|x| x.0).find(|x| links.iter().any(|l| self.ptr(l.1, "bNodeLink", "tosock") == *x));
                    }
                }
                "Metallic" => m.metal = one.unwrap_or(m.metal),
                "Roughness" => m.rough = one.unwrap_or(m.rough),
                "Alpha" => m.alpha = one.unwrap_or(1.0),
                _ => {}
            }
        }
        m
    }
}

pub fn load(data: &[u8]) -> Result<(Vec<Part>, Bones), String> {
    let owned;
    let data = if data.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        owned = unzstd(data)?;
        &owned[..]
    } else if data.starts_with(&[0x1F, 0x8B]) {
        owned = crate::readers::gunzip(data).ok_or("فك ضغط الملف فشل")?;
        &owned[..]
    } else {
        data
    };
    let bad = || "هذا مو ملف بلندر مدعوم".to_string();
    let blocks = blocks(data).ok_or_else(bad)?;
    let dna = blocks.iter().find(|b| &b.code == b"DNA1").and_then(|b| parse_dna(b.data)).ok_or_else(bad)?;
    // كل كتلة ID وراها كتل DATA تخصها
    let mut ids: Vec<Id> = Vec::new();
    for b in &blocks {
        if &b.code == b"DATA" {
            if let Some(last) = ids.last_mut() {
                last.parts.insert(b.old, b.data);
            }
        } else {
            ids.push(Id { main: *b, parts: HashMap::new() });
        }
    }
    let file = File { dna };
    let objects: HashMap<u64, &Id> = ids.iter().filter(|i| file.kind(&i.main) == "Object").map(|i| (i.main.old, i)).collect();
    let meshes: HashMap<u64, &Id> = ids.iter().filter(|i| file.kind(&i.main) == "Mesh").map(|i| (i.main.old, i)).collect();
    let pick = |k: &str| -> HashMap<u64, &Id> { ids.iter().filter(|i| file.kind(&i.main) == k).map(|i| (i.main.old, i)).collect() };
    let (materials, images, armatures) = (pick("Material"), pick("Image"), pick("bArmature"));
    let (mut mats, mut mat_of, mut pics, mut seen) = (Vec::new(), HashMap::new(), Vec::new(), HashMap::new());
    let mut raw = Vec::new();
    for obj in ids.iter().filter(|i| file.kind(&i.main) == "Object") {
        let d = obj.main.data;
        let Some(mesh) = meshes.get(&file.ptr(d, "Object", "data")) else { continue };
        let Some((pos, faces)) = file.geometry(mesh) else { continue };
        // خامة كل خانة: من الشبكة، أو من المجسم نفسه
        let slots = |id: &Id, st: &str| file.ptrs(id, st, file.int(id.main.data, st, "totcol").max(0) as usize);
        let (own, shared) = (slots(obj, "Object"), slots(mesh, "Mesh"));
        let bits = obj.parts.get(&file.ptr(d, "Object", "matbits")).copied().unwrap_or(&[]);
        let slot: Vec<u32> = (0..own.len().max(shared.len())).map(|k| {
            let (a, b) = (own.get(k).copied().unwrap_or(0), shared.get(k).copied().unwrap_or(0));
            let p = if (bits.get(k) == Some(&1) && a != 0) || b == 0 { a } else { b };
            *mat_of.entry(p).or_insert_with(|| materials.get(&p).map_or(u32::MAX, |m| { mats.push(file.material(m, &images, &mut pics, &mut seen)); mats.len() as u32 - 1 }))
        }).collect();
        let which = file.face_mats(mesh, faces.len());
        let corners = faces.iter().map(|f| f.0 + f.1.len()).max().unwrap_or(0);
        let uv = file.uv(mesh, corners);
        let mut piece = crate::readers::Piece { groups: file.weights(obj, mesh, pos.len()), ..Default::default() };
        let mut hidden = std::collections::HashSet::new();
        for (fi, (start, f)) in faces.iter().enumerate().filter(|f| f.1.1.len() >= 3) {
            let mut list = Vec::new();
            triangulate(&pos, f, &mut list);
            for t in &list {
                // الأقطار الداخلية للمضلع ما تنرسم بالسلكي
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let edge = (0..f.len()).any(|i| (f[i] == a && f[(i + 1) % f.len()] == b) || (f[i] == b && f[(i + 1) % f.len()] == a));
                    if !edge {
                        hidden.insert((a.min(b), a.max(b)));
                    }
                }
                if let Some((b, step)) = uv {
                    piece.uv.extend(t.map(|v| {
                        let c = (start + f.iter().position(|x| *x == v).unwrap_or(0)) * step;
                        [f32at(b, c).unwrap_or(0.0), f32at(b, c + 4).unwrap_or(0.0)]
                    }));
                }
                piece.mat.push(slot.get(which[fi] as usize).copied().unwrap_or(u32::MAX));
                piece.tris.push(*t);
            }
        }
        // الرؤوس الي ما يستعملها ولا وجه تنشال
        let mut new = vec![u32::MAX; pos.len()];
        let mut keep = Vec::new();
        for v in piece.tris.iter_mut().flatten() {
            let old = *v as usize;
            if new[old] == u32::MAX {
                new[old] = keep.len() as u32;
                keep.push(old);
            }
            *v = new[old];
        }
        hidden = hidden.into_iter().map(|(a, b)| (new[a as usize], new[b as usize])).map(|(a, b)| (a.min(b), a.max(b))).collect();
        for g in &mut piece.groups {
            g.1 = keep.iter().map(|&i| g.1[i]).collect();
        }
        let mut pos: Vec<V3> = keep.iter().map(|&i| file.place(&objects, obj, pos[i])).collect();
        // المقياس السالب يقلب الأوجه
        let o = file.place(&objects, obj, [0.0; 3]);
        let axis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| sub(file.place(&objects, obj, a), o));
        if dot(axis[0], cross(axis[1], axis[2])) < 0.0 {
            for t in &mut piece.tris {
                t.swap(1, 2);
            }
            for c in piece.uv.chunks_exact_mut(3) {
                c.swap(1, 2);
            }
        }
        for (c, normal) in file.mirrors(&objects, obj) {
            let n = pos.len() as u32;
            if n > 4_000_000 {
                break;
            }
            let side = |p: V3| dot(sub(p, c), normal);
            let flip: Vec<V3> = pos.iter().map(|&p| sub(p, mul(normal, 2.0 * side(p)))).collect();
            // الرؤوس على خط المرآة تنلحم
            let map: Vec<u32> = (0..n).map(|v| if side(pos[v as usize]).abs() < 1e-4 { v } else { v + n }).collect();
            pos.extend(flip);
            let extra: Vec<[u32; 3]> = piece.tris.iter().map(|t| [map[t[0] as usize], map[t[2] as usize], map[t[1] as usize]]).collect();
            let lines: Vec<(u32, u32)> = hidden.iter().map(|&(a, b)| (map[a as usize].min(map[b as usize]), map[a as usize].max(map[b as usize]))).collect();
            piece.tris.extend(extra);
            hidden.extend(lines);
            piece.mat.extend(piece.mat.clone());
            let more: Vec<[f32; 2]> = piece.uv.chunks_exact(3).flat_map(|c| [c[0], c[2], c[1]]).collect();
            piece.uv.extend(more);
            // أوزان الجهة الثانية: نفس العظم باسم الجهة المقابلة
            let old = piece.groups.clone();
            for g in &mut piece.groups {
                g.1.resize(n as usize * 2, 0.0);
            }
            for (name, w) in old {
                let to = other_side(&name);
                let k = piece.groups.iter().position(|g| g.0 == to).unwrap_or_else(|| { piece.groups.push((to, vec![0.0; n as usize * 2])); piece.groups.len() - 1 });
                piece.groups[k].1[n as usize..].copy_from_slice(&w);
            }
        }
        // بلندر Z فوق، ومحركنا Y فوق
        piece.pos = pos.into_iter().map(|w| [w[0], w[2], -w[1]]).collect();
        piece.name = file.id_name(d);
        // مخفي بالعرض، أو نسخة احتياطية
        let hide = file.int(d, "Object", "visibility_flag") & 1 != 0 || file.int(d, "Object", "restrictflag") & 1 != 0;
        let visible = !hide && !piece.name.to_lowercase().contains("backup");
        raw.push((piece, hidden, visible));
        if raw.len() >= 400 {
            break;
        }
    }
    let with_image = raw.iter().filter(|p| p.0.mat.iter().any(|&m| mats.get(m as usize).is_some_and(|m: &crate::readers::Mat| m.image.is_some()))).count();
    let most = match with_image { 0..=3 => 2048, 4..=10 => 1024, 11..=40 => 512, _ => 256 };
    let mut parts = Vec::new();
    for (piece, hidden, visible) in raw {
        let Some((mut mesh, groups)) = crate::readers::build(&piece, &mats, &pics, most, false) else { continue };
        mesh.hidden = hidden;
        parts.push(Part { name: if piece.name.is_empty() { "مجسم".into() } else { piece.name }, mesh, visible, groups });
    }
    if parts.is_empty() {
        return Err("الملف ما بيه أي مجسم (ممكن بس صور مرجعية أو إضاءة)".into());
    }
    // الهيكل: الي أوزان المجسمات تحجي عليه
    let mut bones: Bones = Vec::new();
    for obj in ids.iter().filter(|i| file.kind(&i.main) == "Object") {
        let Some(arm) = armatures.get(&file.ptr(obj.main.data, "Object", "data")) else { continue };
        let mut found: Bones = Vec::new();
        let mut todo: Vec<(&[u8], Option<usize>)> = file.list(arm, file.bytes(arm.main.data, "bArmature", "bonebase"), "Bone").into_iter().map(|b| (b.1, None)).collect();
        while let (Some((b, parent)), true) = (todo.pop(), found.len() < 1024) {
            let w = file.place(&objects, obj, file.vec3(b, "Bone", "arm_head", 0.0));
            let me = found.len();
            found.push((file.text(b, "Bone", "name"), [w[0], w[2], -w[1]], parent));
            todo.extend(file.list(arm, file.bytes(b, "Bone", "childbase"), "Bone").into_iter().map(|c| (c.1, Some(me))));
        }
        let hits = |list: &Bones| list.iter().filter(|b| parts.iter().any(|p| p.groups.iter().any(|g| g.0 == b.0))).count();
        if hits(&found) > hits(&bones) && found.iter().all(|b| b.1.iter().all(|c| c.is_finite())) {
            bones = found;
        }
    }
    Ok((parts, bones))
}

/// اسم العظم المقابل: ‎.L ↔ ‎.R
fn other_side(name: &str) -> String {
    for (a, b) in [(".L", ".R"), ("_L", "_R"), (".l", ".r"), ("_l", "_r"), ("Left", "Right"), ("left", "right")] {
        for (a, b) in [(a, b), (b, a)] {
            if a.len() == 2 {
                if let Some(s) = name.strip_suffix(a) {
                    return format!("{s}{b}");
                }
            } else if name.contains(a) {
                return name.replace(a, b);
            }
        }
    }
    name.to_string()
}
