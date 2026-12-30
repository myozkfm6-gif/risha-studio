//! قراءة مجسمات من ملفات بلندر (‎.blend) من 3.x إلى 5.x. قراءة بيانات بس، ما يتشغل أي سكربت.
//! ينقرا: الشبكات ومواقع المجسمات، ومعدّل المرآة. ما ينقرا: العظام، الخامات، وباقي المعدّلات.
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::HashMap;
use std::io::Read;

pub struct Part {
    pub name: String,
    pub mesh: Mesh,
    pub visible: bool,
}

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
fn triangulate(pos: &[V3], poly: &[u32], out: &mut Vec<[u32; 3]>) {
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
    fn geometry(&self, id: &Id<'a>) -> Option<(Vec<V3>, Vec<Vec<u32>>)> {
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
                    faces.push(corners.get(a..b)?.to_vec());
                }
            }
            None => {
                let p = id.parts.get(&self.ptr(main, "Mesh", "mpoly"))?;
                let size = self.size("MPoly")?;
                for f in 0..nf {
                    let d = p.get(f * size..(f + 1) * size)?;
                    let start = self.int(d, "MPoly", "loopstart") as usize;
                    let len = self.int(d, "MPoly", "totloop") as usize;
                    faces.push(corners.get(start..start.checked_add(len)?)?.to_vec());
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
            p = rotate(p, [1.0, 0.0, 0.0], r[0]);
            p = rotate(p, [0.0, 1.0, 0.0], r[1]);
            p = rotate(p, [0.0, 0.0, 1.0], r[2]);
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

pub fn load(data: &[u8]) -> Result<Vec<Part>, String> {
    let owned;
    let data = if data.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) {
        owned = unzstd(data)?;
        &owned[..]
    } else if data.starts_with(&[0x1F, 0x8B]) {
        return Err("ملف مضغوط بالصيغة القديمة: احفظه من بلندر بدون ضغط".into());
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
    let mut parts = Vec::new();
    for obj in ids.iter().filter(|i| file.kind(&i.main) == "Object") {
        let d = obj.main.data;
        let Some(mesh) = meshes.get(&file.ptr(d, "Object", "data")) else { continue };
        let Some((pos, faces)) = file.geometry(mesh) else { continue };
        let mut tris = Vec::new();
        let mut hidden = std::collections::HashSet::new();
        for f in faces.iter().filter(|f| f.len() >= 3) {
            let start = tris.len();
            triangulate(&pos, f, &mut tris);
            // الأقطار الداخلية للمضلع ما تنرسم بالسلكي
            for t in &tris[start..] {
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let edge = (0..f.len()).any(|i| (f[i] == a && f[(i + 1) % f.len()] == b) || (f[i] == b && f[(i + 1) % f.len()] == a));
                    if !edge {
                        hidden.insert((a.min(b), a.max(b)));
                    }
                }
            }
        }
        let mut pos: Vec<V3> = pos.into_iter().map(|p| file.place(&objects, obj, p)).collect();
        for (c, normal) in file.mirrors(&objects, obj) {
            let n = pos.len() as u32;
            let side = |p: V3| dot(sub(p, c), normal);
            let flip: Vec<V3> = pos.iter().map(|&p| sub(p, mul(normal, 2.0 * side(p)))).collect();
            // الرؤوس على خط المرآة تنلحم
            let map: Vec<u32> = (0..n).map(|v| if side(pos[v as usize]).abs() < 1e-4 { v } else { v + n }).collect();
            pos.extend(flip);
            let extra: Vec<[u32; 3]> = tris.iter().map(|t| [map[t[0] as usize], map[t[2] as usize], map[t[1] as usize]]).collect();
            let lines: Vec<(u32, u32)> = hidden.iter().map(|&(a, b)| (map[a as usize].min(map[b as usize]), map[a as usize].max(map[b as usize]))).collect();
            tris.extend(extra);
            hidden.extend(lines);
        }
        // بلندر Z فوق، ومحركنا Y فوق
        let pos: Vec<V3> = pos.into_iter().map(|w| [w[0], w[2], -w[1]]).collect();
        if pos.iter().flatten().any(|c| !c.is_finite()) || tris.is_empty() {
            continue;
        }
        let used = pos.len() as u32;
        if tris.iter().flatten().any(|&v| v >= used) {
            continue;
        }
        let mut m = Mesh::new(pos, tris);
        m.hidden = hidden;
        crate::edit::drop_unused(&mut m);
        let name = file.bytes(d, "ID", "name").or_else(|| {
            let f = file.field("ID", "name")?;
            d.get(f.off..f.off + f.len)
        }).map(|b| String::from_utf8_lossy(b.split(|&c| c == 0).next().unwrap_or_default()).into_owned()).unwrap_or_default();
        let name = name.get(2..).unwrap_or("مجسم").to_string();
        // مخفي بالعرض، أو نسخة احتياطية
        let hide = file.int(d, "Object", "visibility_flag") & 1 != 0 || file.int(d, "Object", "restrictflag") & 1 != 0;
        let visible = !hide && !name.to_lowercase().contains("backup");
        parts.push(Part { name, mesh: m, visible });
        if parts.len() >= 128 {
            break;
        }
    }
    if parts.is_empty() {
        return Err("الملف ما بيه أي مجسم (ممكن بس صور مرجعية أو إضاءة)".into());
    }
    Ok(parts)
}
