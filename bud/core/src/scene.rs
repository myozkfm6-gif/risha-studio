//! المشهد: عدة مجسمات بمجموعات، تراجع، حفظ المشروع واسترجاعه، وأوامر نصية للواجهة.
use crate::history::History;
use crate::math::*;
use crate::mesh::Mesh;
use crate::remesh::{self, Boolean};
use crate::extra::{self, Multires, Retopo};
use crate::{edit, io, ops};

pub struct Object {
    pub id: u32,
    pub name: String,
    pub visible: bool,
    pub collection: String,
    pub mesh: Mesh,
    /// يزيد كلما تغيرت البنية، حتى الواجهة تعيد رفع المجسم كله
    pub version: u32,
    /// سجل التراجع خاص بكل مجسم فما يضيع من تنتقل
    pub history: History,
    pub multires: Multires,
}

#[derive(Default)]
pub struct Scene {
    pub objects: Vec<Object>,
    pub active: usize,
    next: u32,
    /// المحذوفات (آخر 5) حتى ترجع
    trash: Vec<Object>,
    /// الأوجه المحددة بوضع التحرير (للمجسم النشط)
    pub selected: Vec<usize>,
    /// العزل المحلي: نعرض المجسم النشط بس
    pub local: bool,
    /// رؤوس محددة بالترتيب (وضع الرأس/الحافة)
    pub picked: Vec<u32>,
    pub retopo: Retopo,
}

impl Scene {
    pub fn new() -> Scene {
        let mut s = Scene::default();
        s.add("كرة", Mesh::sphere(65));
        s
    }

    pub fn add(&mut self, name: &str, mesh: Mesh) -> u32 {
        self.next += 1;
        let same = self.objects.iter().filter(|o| o.name == name || o.name.starts_with(&format!("{name} "))).count();
        let name = if same == 0 { name.to_string() } else { format!("{name} {}", same + 1) };
        self.objects.push(Object { id: self.next, name, visible: true, collection: "المشهد".into(), mesh, version: 1, history: History::default(), multires: Multires::default() });
        self.active = self.objects.len() - 1;
        self.selected.clear();
        self.next
    }

    pub fn object(&mut self) -> &mut Object {
        &mut self.objects[self.active]
    }

    pub fn select_object(&mut self, id: u32) {
        if let Some(i) = self.objects.iter().position(|o| o.id == id) {
            if i != self.active {
                self.active = i;
                self.selected.clear();
            }
        }
    }

    /// أي عملية تغير البنية: نحفظ للتراجع ونزيد الإصدار
    pub fn change(&mut self, name: &str, f: impl FnOnce(&mut Mesh)) {
        let o = &mut self.objects[self.active];
        o.history.whole(name, &o.mesh);
        f(&mut o.mesh);
        o.version += 1;
        self.selected.retain(|&f| f < o.mesh.tris.len());
    }

    pub fn undo(&mut self, redo: bool) -> bool {
        let o = &mut self.objects[self.active];
        let done = if redo { o.history.redo(&mut o.mesh) } else { o.history.undo(&mut o.mesh) };
        if done {
            o.version += 1;
            self.selected.clear();
        }
        done
    }

    /// أوامر الواجهة: اسم + أرقام. يرجع false إذا الأمر ما انطبق
    pub fn command(&mut self, name: &str, a: &[f32]) -> bool {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let axis = |i: usize| (arg(i, 0.0) as usize).min(2);
        let sel = self.selected.clone();
        let has_sel = !sel.is_empty();
        let has_mask = self.object().mesh.mask.iter().any(|&k| k > 0.5);
        match name {
            "obj_move" => {
                let mut d = [0.0; 3];
                d[axis(0)] = arg(1, 0.1);
                let step = arg(2, 0.0);
                self.change("تحريك المجسم", |m| {
                    if step > 0.0 {
                        // المحاذاة: المركز يقعد على الشبكة
                        let (lo, hi) = m.bounds();
                        let c = mul(add(lo, hi), 0.5);
                        d = sub(edit::snap(add(c, d), step), c);
                    }
                    extra::transform(m, d, 0, 0.0, [1.0; 3]);
                });
            }
            "obj_rotate" => self.change("تدوير المجسم", |m| extra::transform(m, [0.0; 3], axis(0), arg(1, 0.26), [1.0; 3])),
            "obj_scale" => {
                let k = arg(1, 1.1).clamp(0.05, 20.0);
                let mut v = [k; 3];
                if arg(0, -1.0) >= 0.0 {
                    v = [1.0; 3];
                    v[axis(0)] = k;
                }
                self.change("تكبير المجسم", |m| extra::transform(m, [0.0; 3], 0, 0.0, v));
            }
            "snap" if has_sel || !self.picked.is_empty() => {
                let verts = self.picked_verts();
                self.change("محاذاة", |m| extra::snap_verts(m, &verts, arg(0, 0.1)));
            }
            "quads" => {
                let mut n = 0;
                self.change("أوجه رباعية", |m| n = extra::to_quads(m, 0.7));
                return n > 0;
            }
            "quad_remesh" => self.change("شبكة رباعية", |m| *m = remesh::quad(m, arg(0, 0.06))),
            "separate" if has_sel => {
                let Some((rest, part)) = extra::separate(&self.object().mesh, &sel) else { return false };
                self.change("فصل التحديد", |m| *m = rest);
                self.selected.clear();
                let keep = self.active;
                self.add("مفصول", part);
                self.active = keep;
            }
            "make_face" => {
                let v = self.picked.clone();
                if !(3..=4).contains(&v.len()) { return false; }
                self.change("وجه جديد", |m| { extra::add_face(m, &v); });
                self.picked.clear();
            }
            "delete_faces" if has_sel => {
                if sel.len() >= self.object().mesh.tris.len() { return false; }
                self.change("حذف أوجه", |m| { extra::delete_faces(m, &sel); });
                self.selected.clear();
                self.picked.clear();
            }
            "move_picked" => {
                if self.picked.is_empty() { return false; }
                let v = self.picked.clone();
                self.change("تحريك الرؤوس", |m| { edit::move_proportional(m, &v, [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)], arg(3, 0.0)); });
            }
            "retopo_new" => self.retopo = Retopo::default(),
            "retopo_finish" => {
                if self.retopo.tris.is_empty() { return false; }
                let m = self.retopo.mesh();
                self.retopo = Retopo::default();
                self.add("طوبولوجيا", m);
            }
            "multires_up" | "multires_down" => {
                let o = &mut self.objects[self.active];
                let before = o.mesh.clone();
                let ok = if name == "multires_up" { o.multires.raise(&mut o.mesh) } else { o.multires.lower(&mut o.mesh) };
                if !ok { return false; }
                o.history.whole("مستوى الدقة", &before);
                o.version += 1;
                self.selected.clear();
                self.picked.clear();
            }
            "collection_next" => {
                // ننقل المجسم النشط للمجموعة التالية (أربع مجموعات)
                const GROUPS: [&str; 4] = ["المشهد", "مجموعة 1", "مجموعة 2", "مجموعة 3"];
                let o = self.object();
                let i = GROUPS.iter().position(|g| *g == o.collection).unwrap_or(0);
                o.collection = GROUPS[(i + 1) % 4].into();
            }
            "collection_toggle" => {
                let group = self.object().collection.clone();
                let show = !self.objects.iter().any(|o| o.collection == group && o.visible);
                for o in &mut self.objects {
                    if o.collection == group { o.visible = show; }
                }
            }
            "undo" => return self.undo(false),
            "redo" => return self.undo(true),
            "add_sphere" => { self.add("كرة", placed(Mesh::sphere((arg(0, 65.0) as usize).clamp(4, 158)), self.objects.len())); }
            "add_cube" => { self.add("مكعب", placed(Mesh::cube((arg(0, 24.0) as usize).clamp(1, 120)), self.objects.len())); }
            "delete" => {
                if self.objects.len() < 2 { return false; }
                let gone = self.objects.remove(self.active);
                self.trash.push(gone);
                if self.trash.len() > 5 { self.trash.remove(0); }
                self.active = self.active.min(self.objects.len() - 1);
                self.selected.clear();
            }
            "duplicate" => {
                let o = &self.objects[self.active];
                let (name, mut m) = (o.name.clone(), o.mesh.clone());
                for p in &mut m.pos { p[0] += 0.6; }
                m.rebuild();
                self.add(&name, m);
            }
            "activate" => self.select_object(arg(0, 0.0) as u32),
            "restore" => {
                let Some(o) = self.trash.pop() else { return false };
                self.objects.push(o);
                self.active = self.objects.len() - 1;
                self.selected.clear();
            }
            "visible" => { let o = self.object(); o.visible = !o.visible; }
            "local" => self.local = !self.local,

            "mask_clear" => self.mask(ops::MaskOp::Clear),
            "mask_invert" => self.mask(ops::MaskOp::Invert),
            "mask_expand" => self.mask(ops::MaskOp::Expand),
            "mask_contract" => self.mask(ops::MaskOp::Contract),
            "mask_smooth" => self.mask(ops::MaskOp::Smooth),
            "mask_extract" => {
                let Some(part) = ops::mask_extract(&self.object().mesh, arg(0, 0.05)) else { return false };
                self.add("مستخرج", part);
            }
            "mask_slice" => {
                let Some((rest, cut)) = ops::mask_slice(&self.object().mesh) else { return false };
                self.change("قص القناع", |m| *m = rest);
                let keep = self.active;
                self.add("مقصوص", cut);
                self.active = keep;
            }
            "faceset_from_mask" => {
                let verts: Vec<u32> = (0..self.object().mesh.pos.len() as u32)
                    .filter(|&v| self.objects[self.active].mesh.mask[v as usize] > 0.5).collect();
                if verts.is_empty() { return false; }
                self.change("مجموعة أوجه", |m| { ops::face_set_from(m, &verts); });
            }

            "remesh" => self.change("إعادة بناء", |m| *m = remesh::voxel(m, arg(0, 0.04))),
            "subdivide" => {
                if self.object().mesh.tris.len() > 200_000 { return false; }
                self.change("تقسيم", |m| *m = edit::subdivide(m, arg(0, 1.0) > 0.5));
            }
            "decimate" => self.change("تقليل", |m| edit::decimate(m, arg(0, 0.5))),
            "merge" => self.change("دمج الرؤوس", |m| { m.merge_by_distance(arg(0, 0.01)); }),
            "fill_holes" => self.change("سد الفتحات", |m| { ops::fill_holes(m); }),
            "solidify" => self.change("سماكة", |m| *m = ops::solidify(m, arg(0, 0.05))),
            "mirror" => self.change("مرآة", |m| *m = edit::mirror(m, axis(0))),
            "array" => {
                let count = (arg(0, 3.0) as usize).clamp(2, 8);
                if self.object().mesh.tris.len() * count > 600_000 { return false; }
                let mut step = [0.0; 3];
                step[axis(1)] = arg(2, 2.2);
                self.change("مصفوفة", |m| *m = edit::array(m, count, step));
            }
            "bend" => self.change("ثني", |m| edit::bend(m, axis(0), (axis(0) + 1 + axis(1) % 2) % 3, arg(2, 0.8))),
            "twist" => self.change("لف", |m| edit::twist(m, axis(0), arg(1, 1.0))),
            "weighted_normals" => edit::weighted_normals(&mut self.object().mesh),
            "separate_loose" => {
                let parts = ops::loose_parts(&self.object().mesh);
                if parts.len() < 2 { return false; }
                let mut it = parts.into_iter();
                let first = it.next().unwrap();
                self.change("فصل الأجزاء", |m| *m = first);
                let keep = self.active;
                for p in it { self.add("جزء", p); }
                self.active = keep;
            }
            "union" | "difference" | "intersect" | "join" => {
                // العملية بين المجسم النشط والمجسم المطلوب رقمه
                let id = arg(0, 0.0) as u32;
                let Some(other) = self.objects.iter().position(|o| o.id == id && id != self.objects[self.active].id) else { return false };
                let b = self.objects[other].mesh.clone();
                let op = match name { "union" => Boolean::Union, "difference" => Boolean::Difference, _ => Boolean::Intersect };
                let size = arg(1, 0.035);
                self.change("دمج مجسمين", |m| {
                    if name == "join" {
                        let off = m.pos.len() as u32;
                        m.pos.extend(&b.pos);
                        m.mask.extend(&b.mask);
                        m.tris.extend(b.tris.iter().map(|t| t.map(|v| v + off)));
                        m.face_set.extend(&b.face_set);
                        m.rebuild();
                    } else {
                        *m = remesh::boolean(m, &b, op, size);
                    }
                });
                self.objects.remove(other);
                if other < self.active { self.active -= 1; }
            }

            "filter" => {
                let kind = match arg(0, 0.0) as u32 {
                    0 => ops::Filter::Smooth, 1 => ops::Filter::Inflate, 2 => ops::Filter::Sharpen,
                    3 => ops::Filter::Random, 4 => ops::Filter::Relax, 5 => ops::Filter::Scale,
                    6 => ops::Filter::Sphere, k => ops::Filter::Rotate((k as usize - 7).min(2)),
                };
                self.change("مرشح", |m| { ops::filter(m, kind, arg(1, 0.3)); });
            }
            "cloth_filter" => {
                // جاذبية على القماش غير المقنّع
                let k = arg(0, 0.05);
                self.change("مرشح قماش", |m| {
                    let all: Vec<u32> = (0..m.pos.len() as u32).collect();
                    ops::cloth(m, &all, |_| [0.0, -k, 0.0], 12);
                });
            }
            "pose" => {
                // تدوير/تكبير غير المقنّع حول حافة القناع
                if !has_mask { return false; }
                let mut axis_v = [0.0; 3];
                axis_v[axis(0)] = 1.0;
                self.change("ارتكاز", |m| {
                    let pivot = ops::pivot_from_mask(m);
                    ops::transform_about(m, pivot, axis_v, arg(1, 0.3), arg(2, 1.0), [0.0; 3]);
                });
            }

            "select_clear" => { self.selected.clear(); self.picked.clear(); }
            "extrude" | "extrude_normals" if has_sel => self.change("سحب", |m| {
                edit::extrude(m, &sel, arg(0, 0.2), name == "extrude_normals");
            }),
            "inset" if has_sel => self.change("إدخال", |m| edit::inset(m, &sel, arg(0, 0.25))),
            "shrink_fatten" if has_sel => self.change("نفخ التحديد", |m| {
                for v in edit::verts_of(m, &sel) {
                    let p = add(m.pos[v as usize], mul(m.nor[v as usize], arg(0, 0.05)));
                    m.pos[v as usize] = p;
                }
                m.rebuild();
            }),
            "move" if has_sel => self.change("تحريك التحديد", |m| {
                let verts = edit::verts_of(m, &sel);
                edit::move_proportional(m, &verts, [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)], arg(3, 0.0));
            }),
            "bisect" => {
                let mut n = [0.0; 3];
                n[axis(0)] = 1.0;
                let mut p = [0.0; 3];
                p[axis(0)] = arg(1, 0.0);
                self.change("قطع", |m| edit::bisect(m, p, n, arg(2, 0.0) > 0.5));
            }
            "loop_cut" if has_sel => {
                let t = self.object().mesh.tris[sel[0]];
                let m = &self.object().mesh;
                // أطول حافة بالوجه المحدد
                let (a, b) = (0..3).map(|i| (t[i], t[(i + 1) % 3]))
                    .max_by(|x, y| dist(m.pos[x.0 as usize], m.pos[x.1 as usize]).total_cmp(&dist(m.pos[y.0 as usize], m.pos[y.1 as usize]))).unwrap();
                self.change("حلقة قطع", |m| edit::loop_cut(m, a, b, arg(0, 0.5)));
            }
            "bevel" => {
                if self.object().mesh.tris.len() > 20_000 { return false; }
                self.change("شطف", |m| { edit::bevel(m, arg(0, 0.08), 0.5); });
            }
            _ => return false,
        }
        true
    }

    /// رؤوس التحديد الحالي (أوجه أو رؤوس)
    pub fn picked_verts(&self) -> Vec<u32> {
        let mut v = self.picked.clone();
        v.extend(edit::verts_of(&self.objects[self.active].mesh, &self.selected));
        v.sort_unstable();
        v.dedup();
        v
    }

    fn mask(&mut self, op: ops::MaskOp) {
        let before = self.objects[self.active].mesh.clone();
        self.objects[self.active].history.whole("قناع", &before);
        ops::mask_op(&mut self.objects[self.active].mesh, op);
        self.objects[self.active].version += 1;
    }

    /// ملف المشروع: ترويسة، وبعدها كل مجسم
    pub fn save(&self) -> Vec<u8> {
        let mut out = b"BUD2".to_vec();
        out.extend((self.objects.len() as u32).to_le_bytes());
        out.extend((self.active as u32).to_le_bytes());
        for o in &self.objects {
            for text in [&o.name, &o.collection] {
                out.extend((text.len() as u32).to_le_bytes());
                out.extend(text.as_bytes());
            }
            out.push(o.visible as u8);
            out.extend((o.mesh.pos.len() as u32).to_le_bytes());
            out.extend((o.mesh.tris.len() as u32).to_le_bytes());
            out.extend(o.mesh.pos.iter().flatten().flat_map(|c| c.to_le_bytes()));
            out.extend(o.mesh.mask.iter().flat_map(|c| c.to_le_bytes()));
            out.extend(o.mesh.tris.iter().flatten().flat_map(|c| c.to_le_bytes()));
            out.extend(o.mesh.face_set.iter().flat_map(|c| c.to_le_bytes()));
            let mut hidden: Vec<(u32, u32)> = o.mesh.hidden.iter().copied().collect();
            hidden.sort_unstable();
            out.extend((hidden.len() as u32).to_le_bytes());
            out.extend(hidden.iter().flat_map(|e| [e.0, e.1]).flat_map(|c| c.to_le_bytes()));
        }
        out
    }

    pub fn load(data: &[u8]) -> Result<Scene, String> {
        let bad = || "ملف المشروع تالف".to_string();
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = at.checked_add(n).ok_or_else(bad)?;
            let s = data.get(at..end).ok_or_else(bad)?;
            at = end;
            Ok(s)
        };
        let word = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let v2 = match take(4)? {
            b"BUD2" => true,
            b"BUD1" => false,
            _ => return Err(bad()),
        };
        let count = word(take(4)?);
        let active = word(take(4)?) as usize;
        if count == 0 || count > 256 {
            return Err(bad());
        }
        let mut scene = Scene::default();
        for _ in 0..count {
            let mut text = || -> Result<String, String> {
                let n = word(take(4)?) as usize;
                if n > 4096 { return Err(bad()); }
                String::from_utf8(take(n)?.to_vec()).map_err(|_| bad())
            };
            let name = text()?;
            let collection = text()?;
            let visible = take(1)?[0] != 0;
            let nv = word(take(4)?) as usize;
            let nt = word(take(4)?) as usize;
            if nv > 4_000_000 || nt > 8_000_000 {
                return Err(bad());
            }
            let num = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
            let pos: Vec<V3> = take(nv * 12)?.chunks_exact(12).map(|c| [num(&c[0..4]), num(&c[4..8]), num(&c[8..12])]).collect();
            let mask: Vec<f32> = take(nv * 4)?.chunks_exact(4).map(num).collect();
            let tris: Vec<[u32; 3]> = take(nt * 12)?.chunks_exact(12).map(|c| [word(&c[0..4]), word(&c[4..8]), word(&c[8..12])]).collect();
            let sets: Vec<u32> = take(nt * 4)?.chunks_exact(4).map(word).collect();
            if tris.iter().flatten().any(|&v| v as usize >= nv) || pos.iter().flatten().any(|c| !c.is_finite()) {
                return Err(bad());
            }
            let mut mesh = Mesh::new(pos, tris);
            mesh.mask = mask;
            mesh.face_set = sets;
            if v2 {
                let n = word(take(4)?) as usize;
                if n > nt * 3 {
                    return Err(bad());
                }
                mesh.hidden = take(n * 8)?.chunks_exact(8).map(|c| (word(&c[0..4]), word(&c[4..8]))).collect();
            }
            scene.add(&name, mesh);
            let o = scene.object();
            o.name = name;
            o.collection = collection;
            o.visible = visible;
        }
        scene.active = active.min(scene.objects.len() - 1);
        Ok(scene)
    }

    /// يستورد ملف حسب امتداده كمجسم جديد
    pub fn import(&mut self, file: &str, data: &[u8]) -> Result<(), String> {
        let lower = file.to_lowercase();
        if lower.ends_with(".blend") {
            return self.import_blend(data);
        }
        let mut mesh = if lower.ends_with(".obj") {
            io::from_obj(&String::from_utf8_lossy(data))?
        } else if lower.ends_with(".stl") {
            io::from_stl(data)?
        } else if lower.ends_with(".glb") {
            io::from_glb(data)?
        } else {
            return Err("الصيغ المدعومة: BLEND و OBJ و STL و GLB".into());
        };
        // نوسطه ونخليه بحجم المشهد
        let (lo, hi) = mesh.bounds();
        let c = mul(add(lo, hi), 0.5);
        let size = (0..3).map(|i| hi[i] - lo[i]).fold(1e-6, f32::max);
        for p in &mut mesh.pos {
            *p = mul(sub(*p, c), 2.0 / size);
        }
        mesh.rebuild();
        self.add("مستورد", mesh);
        Ok(())
    }

    /// كل مجسمات ملف بلندر: نوسطها وياها ونخليها بحجم المشهد
    fn import_blend(&mut self, data: &[u8]) -> Result<(), String> {
        let parts = crate::blend::load(data)?;
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for p in parts.iter().filter(|p| p.visible).chain(parts.iter().take(1)) {
            let (a, b) = p.mesh.bounds();
            for i in 0..3 {
                lo[i] = lo[i].min(a[i]);
                hi[i] = hi[i].max(b[i]);
            }
        }
        let c = mul(add(lo, hi), 0.5);
        let k = 2.0 / (0..3).map(|i| hi[i] - lo[i]).fold(1e-6, f32::max);
        for part in parts {
            let mut m = part.mesh;
            for p in &mut m.pos {
                *p = mul(sub(*p, c), k);
            }
            m.rebuild();
            self.add(&part.name, m);
            let o = self.object();
            o.collection = "من بلندر".into();
            o.visible = part.visible;
        }
        Ok(())
    }

    pub fn export(&self, file: &str) -> Vec<u8> {
        let list: Vec<(&str, &Mesh)> = self.objects.iter().filter(|o| o.visible).map(|o| (o.name.as_str(), &o.mesh)).collect();
        let lower = file.to_lowercase();
        if lower.ends_with(".obj") {
            io::to_obj(&list).into_bytes()
        } else if lower.ends_with(".stl") {
            io::to_stl(&list.iter().map(|x| x.1).collect::<Vec<_>>())
        } else {
            io::to_glb(&list)
        }
    }
}

/// المجسم الجديد يطلع أصغر وعلى جنب حتى ما يغطي الموجود
fn placed(mut m: Mesh, count: usize) -> Mesh {
    if count > 0 {
        let x = 1.5 * ((count + 1) / 2) as f32 * if count % 2 == 1 { 1.0 } else { -1.0 };
        for p in &mut m.pos {
            *p = add(mul(*p, 0.45), [x, 0.0, 0.0]);
        }
        m.rebuild();
    }
    m
}
