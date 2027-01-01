//! المشهد: عدة مجسمات بمجموعات، تراجع، حفظ المشروع واسترجاعه، وأوامر نصية للواجهة.
use crate::history::History;
use crate::math::*;
use crate::mesh::Mesh;
use crate::remesh::{self, Boolean};
use crate::extra::{self, Multires, Retopo};
use crate::cinema::Stage;
use crate::curve::{Curve, Point};
use crate::paint::{self, Material};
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
    /// مجموعات الأوزان والأشكال
    pub deform: crate::armature::Deform,
    /// الرؤوس والعموديات بعد التشويه (للعرض)
    pub posed: Option<(Vec<V3>, Vec<V3>)>,
    /// نتيجة المحاكاة: مواقع كل إطار
    pub cache: Vec<Vec<V3>>,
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
    /// خانة الخامة المختارة للتعديل
    pub slot: usize,
    /// لون التلوين الحالي
    pub color: V3,
    /// مؤشر 3D: مكان المجسمات الجديدة ومركز التدوير
    pub cursor: V3,
    /// آخر تقرير فحص
    pub report: String,
    /// الكاميرات والأضواء والخط الزمني
    pub stage: Stage,
    /// الهيكل العظمي والحركات
    pub rig: crate::armature::Armature,
    /// نعرض وضع الراحة (وقت النحت والتحرير)
    pub show_rest: bool,
    /// الجاذبية والأرضية ومجالات القوة والمفاصل
    pub world: crate::physics::World,
}

impl Scene {
    pub fn new() -> Scene {
        let mut s = Scene { color: [0.85, 0.25, 0.2], ..Default::default() };
        s.add("كرة", Mesh::sphere(65));
        s
    }

    pub fn add(&mut self, name: &str, mesh: Mesh) -> u32 {
        self.next += 1;
        let same = self.objects.iter().filter(|o| o.name == name || o.name.starts_with(&format!("{name} "))).count();
        let name = if same == 0 { name.to_string() } else { format!("{name} {}", same + 1) };
        self.objects.push(Object { id: self.next, name, visible: true, collection: "المشهد".into(), mesh, version: 1, history: History::default(), multires: Multires::default(), deform: Default::default(), posed: None, cache: Vec::new() });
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
        let done = self.run(name, a);
        if done {
            if name == "frame" {
                self.animate(self.stage.frame as f32);
            }
            self.update_pose();
        }
        done
    }

    fn run(&mut self, name: &str, a: &[f32]) -> bool {
        if name == "show_rest" {
            self.show_rest = a.first().copied().unwrap_or(0.0) > 0.5;
            return true;
        }
        if let Some(done) = self.graph_command(name, a) {
            return done;
        }
        if let Some(done) = self.pro_command(name, a) {
            return done;
        }
        if let Some(done) = self.studio_command(name, a) {
            return done;
        }
        if let Some(done) = self.sim_command(name, a) {
            return done;
        }
        if let Some(done) = self.motion_command(name, a) {
            return done;
        }
        if let Some(done) = self.rig_command(name, a) {
            return done;
        }
        if let Some(done) = self.build_command(name, a) {
            return done;
        }
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let axis = |i: usize| (arg(i, 0.0) as usize).min(2);
        let sel = self.selected.clone();
        let has_sel = !sel.is_empty();
        let has_mask = self.object().mesh.mask.iter().any(|&k| k > 0.5);
        let id = self.objects[self.active].id;
        if let Some(done) = self.stage.command(name, a, id, self.color) {
            return done;
        }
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
            "color" => self.color = [arg(0, 1.0), arg(1, 1.0), arg(2, 1.0)].map(|c| c.clamp(0.0, 1.0)),
            "slot" => self.slot = (arg(0, 0.0) as usize).min(paint::SLOTS - 1),
            "material_add" => {
                if self.object().mesh.paint.materials.len() >= paint::SLOTS { return false; }
                let color = self.color;
                let mut slot = 0;
                self.change("خانة خامة", |m| {
                    if m.paint.materials.is_empty() {
                        m.paint.materials.push(Material::default());
                    }
                    m.paint.materials.push(Material { color, ..Material::default() });
                    slot = m.paint.materials.len() - 1;
                });
                self.slot = slot;
            }
            "material_set" => {
                let (slot, key, v) = (self.slot, arg(0, 0.0) as usize, arg(1, 0.0));
                if key >= Material::TOTAL { return false; }
                self.change("خاصية خامة", |m| {
                    if m.paint.materials.len() <= slot {
                        m.paint.materials.resize(slot + 1, Material::default());
                    }
                    m.paint.materials[slot].set(key, v);
                });
            }
            // يحط لون التلوين بخانة اللون المطلوبة: 0 الأساس، 1 الإشعاع، 2..4 التدرج، 5 المزج
            "material_color" => {
                let (slot, key, c) = (self.slot, (arg(0, 0.0) as usize).min(5), self.color);
                self.change("لون خامة", |m| {
                    if m.paint.materials.len() <= slot {
                        m.paint.materials.resize(slot + 1, Material::default());
                    }
                    for i in 0..3 {
                        m.paint.materials[slot].set(key * 3 + i, c[i]);
                    }
                });
            }
            "material_preset" => {
                let Some(mat) = Material::preset(arg(0, 0.0) as usize) else { return false };
                let slot = self.slot;
                self.change("خامة جاهزة", |m| {
                    if m.paint.materials.len() <= slot {
                        m.paint.materials.resize(slot + 1, Material::default());
                    }
                    m.paint.materials[slot] = mat;
                });
            }
            "pattern_bake" => self.change("خبز النقش", |m| paint::bake(m, false)),
            "occlusion_bake" => self.change("خبز ظل الزوايا", |m| paint::bake(m, true)),
            "material_assign" => {
                let slot = self.slot as u8;
                self.change("إسناد خامة", |m| {
                    m.paint.slot.resize(m.tris.len(), 0);
                    if sel.is_empty() {
                        m.paint.slot.fill(slot);
                    } else {
                        for &f in &sel {
                            if let Some(s) = m.paint.slot.get_mut(f) { *s = slot; }
                        }
                    }
                });
            }
            "color_fill" => {
                let c = self.color;
                self.change("تعبئة لون", |m| paint::fill_color(m, &sel, c));
            }
            "color_clear" => self.change("مسح الألوان", |m| m.paint.colors.clear()),
            "seam_mark" | "seam_clear" => {
                let mark = name == "seam_mark";
                let picked = self.picked.clone();
                // حواف الأوجه المحددة الخارجية، أو الحافة المحددة
                let mut edges = std::collections::HashMap::new();
                for &f in &sel {
                    let t = self.object().mesh.tris[f];
                    for i in 0..3 {
                        let (a, b) = (t[i], t[(i + 1) % 3]);
                        *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
                let mut list: Vec<(u32, u32)> = edges.into_iter().filter(|e| e.1 == 1).map(|e| e.0).collect();
                list.extend(picked.windows(2).map(|w| (w[0].min(w[1]), w[0].max(w[1]))));
                if list.is_empty() && mark { return false; }
                self.change("درز", |m| {
                    if mark {
                        m.paint.seams.extend(list);
                    } else if list.is_empty() {
                        m.paint.seams.clear();
                    } else {
                        for e in list { m.paint.seams.remove(&e); }
                    }
                });
            }
            "unwrap" | "smart_uv" => {
                if self.object().mesh.tris.len() > 200_000 { return false; }
                let seams = name == "unwrap";
                self.change("فرد UV", |m| { paint::unwrap(m, seams, if seams { 1.35 } else { 1.15 }); });
            }
            "texture_new" => {
                if self.object().mesh.tris.len() > 200_000 { return false; }
                let c = self.color;
                self.change("صورة جديدة", |m| {
                    if m.paint.uv.len() != m.tris.len() * 3 {
                        paint::unwrap(m, true, 1.15);
                    }
                    paint::blank_texture(m, c);
                });
            }
            "texture_remove" => self.change("حذف الصورة", |m| m.paint.texture.clear()),

            "add_curve" => { self.add("منحني", Curve::new(arg(0, 1.0) > 0.5).mesh()); }
            "curve_set" | "curve_point_add" | "curve_point_remove" | "curve_point_move" | "curve_point" => {
                let Some(mut c) = self.object().mesh.curve.clone() else { return false };
                let i = (arg(0, 0.0) as usize).min(c.points.len() - 1);
                match name {
                    "curve_set" => match arg(0, 0.0) as u32 {
                        0 => c.bevel = arg(1, 0.08).clamp(0.0, 1.0),
                        1 => c.extrude = arg(1, 0.0).clamp(0.0, 1.0),
                        2 => c.cyclic = arg(1, 0.0) > 0.5,
                        _ => c.bezier = arg(1, 0.0) > 0.5,
                    },
                    "curve_point_add" => {
                        if c.points.len() >= 64 { return false; }
                        let last = c.points[c.points.len() - 1];
                        let prev = c.points[c.points.len().saturating_sub(2)];
                        c.points.push(Point { co: add(last.co, mul(sub(last.co, prev.co), 0.6)), ..last });
                    }
                    "curve_point_remove" => {
                        if c.points.len() <= 2 { return false; }
                        c.points.remove(i);
                    }
                    "curve_point_move" => c.points[i].co = add(c.points[i].co, [arg(1, 0.0), arg(2, 0.0), arg(3, 0.0)]),
                    _ => match arg(1, 0.0) as u32 {
                        0 => c.points[i].radius = arg(2, 1.0).clamp(0.0, 8.0),
                        1 => c.points[i].tilt = arg(2, 0.0),
                        k => c.points[i].handle[(k as usize - 2).min(2)] = arg(2, 0.0),
                    },
                }
                self.change("منحني", |m| {
                    let paint = std::mem::take(&mut m.paint);
                    *m = c.mesh();
                    m.paint = paint;
                    m.paint.fit(m.pos.len(), m.tris.len());
                });
            }
            "curve_to_mesh" => {
                if self.object().mesh.curve.is_none() { return false; }
                self.change("منحني لمجسم", |m| m.curve = None);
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

    pub fn center_of(&self, id: u32) -> Option<V3> {
        let o = self.objects.iter().find(|o| o.id == id)?;
        let (lo, hi) = o.mesh.bounds();
        Some(mul(add(lo, hi), 0.5))
    }

    /// بيانات الرسم النهائي لإطار
    pub fn render_data(&self, frame: f32) -> Vec<f32> {
        let path = |id: u32, t: f32| self.objects.iter().find(|o| o.id == id).and_then(|o| o.mesh.curve.as_ref()).map(|c| c.along(t));
        self.stage.pack(frame, &|id| self.center_of(id), &path)
    }

    /// أرقام الواجهة: الاختيارات الحالية وقيمها
    pub fn state(&self) -> Vec<f32> {
        let st = &self.stage;
        let m = &self.objects[self.active].mesh;
        let cam = &st.cameras[st.camera.min(st.cameras.len() - 1)];
        let light = st.lights.get(st.light);
        let mut o = vec![
            self.slot as f32, m.paint.materials.len() as f32, self.color[0], self.color[1], self.color[2],
            st.camera as f32, st.cameras.len() as f32, st.frame as f32, st.end as f32, st.light as f32, st.lights.len() as f32,
        ];
        let material = m.paint.material(self.slot as u8);
        o.extend(material.pack());
        // 37: الكاميرا
        o.extend([cam.focal, cam.ortho as u8 as f32, cam.ortho_scale, cam.dof as u8 as f32, cam.aperture, cam.shake, cam.shake_speed, cam.path_offset]);
        // 45: الضوء
        o.extend(light.map_or([0.0; 4], |l| [l.power, l.radius, l.angle, l.shadow as u8 as f32]));
        // 49: التصيير
        o.extend([st.ao as u8 as f32, st.contact as u8 as f32, st.shadows as u8 as f32, st.softness, st.blur as f32,
            st.transparent as u8 as f32, st.line_art as u8 as f32, st.world_power]);
        // 57: المجسم النشط ثم الكل (مركز ونصف قطر)
        let sphere = |lo: V3, hi: V3| { let c = mul(add(lo, hi), 0.5); [c[0], c[1], c[2], dist(lo, hi) * 0.5] };
        let (lo, hi) = m.bounds();
        o.extend(sphere(lo, hi));
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for x in self.objects.iter().filter(|x| x.visible) {
            let (a, b) = x.mesh.bounds();
            for i in 0..3 {
                lo[i] = lo[i].min(a[i]);
                hi[i] = hi[i].max(b[i]);
            }
        }
        if lo[0] > hi[0] {
            (lo, hi) = ([-1.0; 3], [1.0; 3]);
        }
        o.extend(sphere(lo, hi));
        // 65: علامات الكاميرا ومفاتيحها على الخط الزمني
        o.push(cam.keys.len() as f32);
        o.push(st.markers.len() as f32);
        // 67: نقاط المنحني
        let points = m.curve.as_ref().map(|c| c.points.as_slice()).unwrap_or(&[]);
        o.push(points.len() as f32);
        o.extend(points.iter().flat_map(|p| p.co));
        o
    }

    fn mask(&mut self, op: ops::MaskOp) {
        let before = self.objects[self.active].mesh.clone();
        self.objects[self.active].history.whole("قناع", &before);
        ops::mask_op(&mut self.objects[self.active].mesh, op);
        self.objects[self.active].version += 1;
    }

    /// ملف المشروع: ترويسة، وبعدها كل مجسم
    pub fn save(&self) -> Vec<u8> {
        let mut out = b"BUD6".to_vec();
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
            out.extend(o.id.to_le_bytes());
            write_extra(&mut out, &o.mesh);
        }
        block(&mut out, &floats(self.stage.save().into_iter()));
        let deform: Vec<&crate::armature::Deform> = self.objects.iter().map(|o| &o.deform).collect();
        block(&mut out, &serde_json::to_vec(&(&self.rig, deform, &self.world)).unwrap_or_default());
        for o in &self.objects {
            block(&mut out, &floats(o.cache.iter().flatten().flatten().copied()));
        }
        for o in &self.objects {
            block(&mut out, &floats(o.mesh.paint.materials.iter().flat_map(|m| m.extra)));
        }
        for o in &self.objects {
            for map in &o.mesh.paint.maps {
                block(&mut out, map);
            }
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
        let version = match take(4)? {
            b"BUD6" => 6,
            b"BUD5" => 5,
            b"BUD4" => 4,
            b"BUD3" => 3,
            b"BUD2" => 2,
            b"BUD1" => 1,
            _ => return Err(bad()),
        };
        let count = word(take(4)?);
        let active = word(take(4)?) as usize;
        if count == 0 || count > 256 {
            return Err(bad());
        }
        let mut scene = Scene { color: [0.85, 0.25, 0.2], ..Default::default() };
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
            if version >= 2 {
                let n = word(take(4)?) as usize;
                if n > nt * 3 {
                    return Err(bad());
                }
                mesh.hidden = take(n * 8)?.chunks_exact(8).map(|c| (word(&c[0..4]), word(&c[4..8]))).collect();
            }
            let mut id = 0;
            if version >= 3 {
                id = word(take(4)?);
                read_extra(&mut take, &mut mesh).ok_or_else(bad)?;
            }
            scene.add(&name, mesh);
            let o = scene.object();
            o.name = name;
            o.collection = collection;
            o.visible = visible;
            // أرقام المجسمات تنحفظ حتى تبقى روابط الكاميرا
            if id > 0 && id < 1_000_000 {
                o.id = id;
                scene.next = scene.next.max(id);
            }
        }
        if version >= 3 {
            let n = word(take(4)?) as usize;
            let nums: Vec<f32> = take(n)?.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
            scene.stage = Stage::load(&nums).ok_or_else(bad)?;
        }
        if version >= 4 {
            let n = word(take(4)?) as usize;
            let (rig, deform, world): (crate::armature::Armature, Vec<crate::armature::Deform>, crate::physics::World) = serde_json::from_slice(take(n)?).map_err(|_| bad())?;
            if !rig.valid() {
                return Err(bad());
            }
            scene.rig = rig;
            scene.world = world;
            for (o, d) in scene.objects.iter_mut().zip(deform) {
                o.deform = d;
            }
            for i in 0..scene.objects.len() {
                let n = word(take(4)?) as usize;
                let o = &mut scene.objects[i];
                let size = o.mesh.pos.len() * 12;
                let data = take(n)?;
                if size > 0 && n % size == 0 {
                    let num = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
                    o.cache = data.chunks_exact(size).map(|f| f.chunks_exact(12).map(|c| [num(&c[0..4]), num(&c[4..8]), num(&c[8..12])]).collect()).collect();
                }
            }
            // خانات الخامة الإضافية (الملفات القديمة ما بيها)
            for i in 0..if version >= 5 { scene.objects.len() } else { 0 } {
                let head = take(4)?;
                let data = take(word(head) as usize)?;
                let numbers: Vec<f32> = data.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).filter(|v| v.is_finite()).collect();
                for (m, extra) in scene.objects[i].mesh.paint.materials.iter_mut().zip(numbers.chunks_exact(paint::EXTRA)) {
                    m.extra.copy_from_slice(extra);
                }
            }
            for i in 0..if version >= 6 { scene.objects.len() } else { 0 } {
                for k in 0..3 {
                    let head = take(4)?;
                    let data = take(word(head) as usize)?;
                    if paint::side(data) > 0 {
                        scene.objects[i].mesh.paint.maps[k] = data.to_vec();
                    }
                }
            }
        }
        scene.active = active.min(scene.objects.len() - 1);
        scene.update_pose();
        Ok(scene)
    }

    /// يستورد ملف حسب امتداده كمجسم جديد
    pub fn import(&mut self, file: &str, data: &[u8]) -> Result<(), String> {
        let lower = file.to_lowercase();
        if lower.ends_with(".blend") {
            return self.import_blend(data);
        }
        if lower.ends_with(".budt") {
            return self.import_template(data);
        }
        // مشروع «بُعد»: نضيف مجسماته للمشهد الحالي بألوانها
        if lower.ends_with(".bud") {
            let mut other = Scene::load(data)?;
            // المشهد بعده الكرة الأولى بلا أي تعديل: نفتح المشروع بكامله بدالها
            let fresh = self.objects.len() == 1 && self.objects[0].name == "كرة" && self.objects[0].version == 1
                && self.objects[0].history.names().is_empty() && self.rig.bones.is_empty();
            if fresh {
                // إصدار جديد حتى الشاشة تعيد رفع الشبكات
                for o in &mut other.objects {
                    o.version += 2;
                }
                *self = other;
                return Ok(());
            }
            // مشهد بيه شغل: ننضيف المجسمات بأوزانها، والعظام وحركتها إذا المشهد ما بيه عظام
            for o in other.objects {
                let paint = o.mesh.paint.clone();
                self.add(&o.name, o.mesh);
                self.object().mesh.paint = paint;
                self.object().deform = o.deform;
            }
            if self.rig.bones.is_empty() && !other.rig.bones.is_empty() {
                self.rig = other.rig;
                // مفاتيح المجسمات والأضواء مربوطة بأرقام المشهد القديم
                for a in &mut self.rig.actions {
                    a.channels.retain(|c| c.target.kind == 0);
                }
            }
            self.update_pose();
            return Ok(());
        }
        if lower.ends_with(".bvh") {
            return self.import_bvh(file, data);
        }
        // أرشيف بيه ملف بلندر أو مشروع: ينفتح من جوّه
        if data.starts_with(b"PK\x03\x04") && (lower.ends_with(".zip") || !lower.contains('.')) {
            let mut files = crate::readers::unzip(data)?;
            if let Some(at) = files.iter().position(|f| ["blend", "bud", "budt"].contains(&crate::readers::ext(&f.0).as_str())).filter(|_| crate::readers::best(&files).is_none_or(|b| crate::readers::ext(&files[b].0) == "blend")) {
                let (name, body) = files.swap_remove(at);
                return self.import(&name, &body);
            }
        }
        if data.starts_with(b"BLENDER") || data.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
            return self.import_blend(data);
        }
        let pack = crate::readers::read(file, data, &Vec::new())?;
        self.import_pack(pack)
    }

    /// محتوى ملف خارجي بأي صيغة: نوسطه ونخليه بحجم المشهد، كل قطعة باسمها وخاماتها، وعظامه وياه
    fn import_pack(&mut self, pack: crate::readers::Pack) -> Result<(), String> {
        let with_image = pack.pieces.iter().filter(|p| p.mat.iter().any(|&m| pack.mats.get(m as usize).is_some_and(|m| m.image.is_some()))).count();
        let most = match with_image { 0..=3 => 2048, 4..=10 => 1024, 11..=40 => 512, _ => 256 };
        // أكثر من 200 قطعة: الباقي يندمج بآخر وحدة حتى ما يضيع شي
        let mut parts = Vec::new();
        for p in &pack.pieces {
            if let Some((m, g)) = crate::readers::build(p, &pack.mats, &pack.images, most, true) {
                parts.push((p.name.trim().chars().take(60).collect::<String>(), m, g));
            }
        }
        if parts.is_empty() {
            return Err("الملف ما بيه أوجه صالحة".into());
        }
        if parts.len() > 400 {
            return Err(format!("الملف بيه {} قطعة منفصلة. ادمجها ببرنامجها الأصلي وجرب مرة ثانية", parts.len()));
        }
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (_, m, _) in &parts {
            let (a, b) = m.bounds();
            for i in 0..3 {
                lo[i] = lo[i].min(a[i]);
                hi[i] = hi[i].max(b[i]);
            }
        }
        let c = mul(add(lo, hi), 0.5);
        let k = 2.0 / (0..3).map(|i| hi[i] - lo[i]).fold(1e-6, f32::max);
        let first = self.objects.len();
        let mut weights = Vec::new();
        for (name, mut m, g) in parts {
            for p in &mut m.pos {
                *p = mul(sub(*p, c), k);
            }
            m.rebuild();
            let paint = m.paint.clone();
            self.add(if name.is_empty() { "مستورد" } else { &name }, m);
            self.object().mesh.paint = paint;
            weights.push(g);
        }
        if !pack.bones.is_empty() {
            self.attach_rig(first, (c, k), pack.bones, weights);
        }
        Ok(())
    }

    /// هيكل وأوزان ملف مستورد (FBX): العظام بنفس توسيط المجسمات
    #[allow(clippy::type_complexity)]
    fn attach_rig(&mut self, first: usize, (c, k): (V3, f32), bones: Vec<(String, V3, Option<usize>)>, weights: Vec<Vec<(String, Vec<f32>)>>) {
        let base = self.rig.bones.len();
        let place = |p: V3| mul(sub(p, c), k);
        for (i, (name, head, parent)) in bones.iter().enumerate() {
            let tail = bones.iter().find(|b| b.2 == Some(i)).map_or_else(|| add(place(*head), [0.0, 0.15, 0.0]), |b| place(b.1));
            self.rig.bones.push(crate::rig::Bone { name: name.clone(), parent: parent.map(|p| base + p), head: place(*head), tail, segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.1, ..Default::default() });
        }
        self.rig.pose.resize_with(self.rig.bones.len(), Default::default);
        for (o, groups) in self.objects[first..].iter_mut().zip(weights) {
            let n = o.mesh.pos.len();
            for (name, w) in groups.into_iter().filter(|g| g.1.len() == n) {
                o.deform.groups.push(crate::armature::Group { name, w, locked: false });
            }
        }
    }

    /// كل مجسمات ملف بلندر: نوسطها وياها ونخليها بحجم المشهد
    fn import_blend(&mut self, data: &[u8]) -> Result<(), String> {
        let (parts, bones) = crate::blend::load(data)?;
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
        let first = self.objects.len();
        let mut weights = Vec::new();
        for part in parts {
            let mut m = part.mesh;
            for p in &mut m.pos {
                *p = mul(sub(*p, c), k);
            }
            m.rebuild();
            let paint = m.paint.clone();
            self.add(&part.name, m);
            weights.push(part.groups);
            let o = self.object();
            o.mesh.paint = paint;
            o.collection = "من بلندر".into();
            o.visible = part.visible;
        }
        if !bones.is_empty() {
            self.attach_rig(first, (c, k), bones, weights);
        }
        Ok(())
    }

    pub fn export(&self, file: &str) -> Vec<u8> {
        let list: Vec<(&str, &Mesh)> = self.objects.iter().filter(|o| o.visible).map(|o| (o.name.as_str(), &o.mesh)).collect();
        let lower = file.to_lowercase();
        // المجسم النشط وحده (لمكتبة الأصول)
        if lower.ends_with(".bud") {
            let Ok(mut one) = Scene::load(&self.save()) else { return Vec::new() };
            let keep = one.objects.swap_remove(self.active);
            one.objects = vec![keep];
            one.active = 0;
            return one.save();
        }
        if lower.ends_with(".obj") {
            io::to_obj(&list).into_bytes()
        } else if lower.ends_with(".stl") {
            io::to_stl(&list.iter().map(|x| x.1).collect::<Vec<_>>())
        } else if lower.ends_with(".3mf") {
            crate::formats::to_3mf(&list)
        } else if lower.ends_with(".usda") {
            crate::formats::to_usda(self).into_bytes()
        } else if lower.ends_with(".fbx") {
            crate::formats::to_fbx(self)
        } else if lower.ends_with(".mdd") {
            let o = &self.objects[self.active];
            let still = vec![o.mesh.pos.clone()];
            crate::formats::to_mdd(if o.cache.is_empty() { &still } else { &o.cache })
        } else if lower.ends_with(".usdz") {
            crate::formats::usdz(crate::formats::to_usda(self).as_bytes())
        } else {
            let (frames, times) = self.baked_frames();
            io::to_glb_anim(&list, &frames, &times)
        }
    }

    /// مواقع رؤوس كل مجسم ظاهر على طول الخط الزمني (لحد 96 عينة)، فارغ إذا ماكو حركة
    fn baked_frames(&self) -> (Vec<Vec<Vec<V3>>>, Vec<f32>) {
        if self.rig.actions.iter().all(|a| a.channels.is_empty()) {
            return Default::default();
        }
        let Ok(mut copy) = Scene::load(&self.save()) else { return Default::default() };
        let end = copy.stage.end.clamp(1, 1200);
        let step = end.div_ceil(95).max(1);
        let mut frames: Vec<Vec<Vec<V3>>> = vec![Vec::new(); copy.objects.iter().filter(|o| o.visible).count()];
        let mut times = Vec::new();
        for f in (0..=end).step_by(step as usize) {
            copy.stage.frame = f;
            copy.animate(f as f32);
            copy.update_pose();
            for (slot, o) in frames.iter_mut().zip(copy.objects.iter().filter(|o| o.visible)) {
                slot.push(o.posed.as_ref().map_or_else(|| o.mesh.pos.clone(), |p| p.0.clone()));
            }
            times.push(f as f32 / 24.0);
        }
        (frames, times)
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

/// قسم مصفوفة: طول ثم البيانات
fn block(out: &mut Vec<u8>, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
}

fn floats(v: impl Iterator<Item = f32>) -> Vec<u8> {
    v.flat_map(|c| c.to_le_bytes()).collect()
}

/// الألوان والخامات والمنحني (صيغة BUD3)
fn write_extra(out: &mut Vec<u8>, m: &Mesh) {
    let p = &m.paint;
    block(out, &floats(p.colors.iter().flatten().copied()));
    block(out, &floats(p.uv.iter().flatten().copied()));
    let mut seams: Vec<(u32, u32)> = p.seams.iter().copied().collect();
    seams.sort_unstable();
    block(out, &seams.iter().flat_map(|e| [e.0, e.1]).flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>());
    block(out, &p.slot);
    block(out, &floats(p.materials.iter().flat_map(|m| m.pack())));
    block(out, &p.texture);
    let curve = m.curve.as_ref().map_or(Vec::new(), |c| {
        let head = [c.bezier as u8 as f32, c.bevel, c.extrude, c.cyclic as u8 as f32];
        floats(head.into_iter().chain(c.points.iter().flat_map(|p| [p.co[0], p.co[1], p.co[2], p.handle[0], p.handle[1], p.handle[2], p.radius, p.tilt])))
    });
    block(out, &curve);
}

fn read_extra<'a>(take: &mut impl FnMut(usize) -> Result<&'a [u8], String>, m: &mut Mesh) -> Option<()> {
    let mut next = || -> Option<&'a [u8]> {
        let n = u32::from_le_bytes(take(4).ok()?.try_into().ok()?) as usize;
        take(n).ok()
    };
    let nums = |b: &[u8]| -> Option<Vec<f32>> {
        let v: Vec<f32> = b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        v.iter().all(|x| x.is_finite()).then_some(v)
    };
    let colors = nums(next()?)?;
    if !colors.is_empty() && colors.len() != m.pos.len() * 3 { return None; }
    m.paint.colors = colors.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    let uv = nums(next()?)?;
    if !uv.is_empty() && uv.len() != m.tris.len() * 6 { return None; }
    m.paint.uv = uv.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
    let word = |c: &[u8]| u32::from_le_bytes(c.try_into().unwrap());
    m.paint.seams = next()?.chunks_exact(8).map(|c| (word(&c[0..4]), word(&c[4..8]))).collect();
    let slot = next()?;
    if !slot.is_empty() && slot.len() != m.tris.len() { return None; }
    m.paint.slot = slot.to_vec();
    m.paint.materials = nums(next()?)?.chunks_exact(Material::FLOATS).take(paint::SLOTS).map(Material::unpack).collect();
    let texture = next()?;
    if !texture.is_empty() && paint::side(texture) == 0 { return None; }
    m.paint.texture = texture.to_vec();
    let c = nums(next()?)?;
    if !c.is_empty() {
        if c.len() < 4 + 16 || c.len() > 4 + 64 * 8 || (c.len() - 4) % 8 != 0 { return None; }
        let points = c[4..].chunks_exact(8).map(|p| Point { co: [p[0], p[1], p[2]], handle: [p[3], p[4], p[5]], radius: p[6], tilt: p[7] }).collect();
        m.curve = Some(Box::new(Curve { bezier: c[0] > 0.5, bevel: c[1], extrude: c[2], cyclic: c[3] > 0.5, points }));
    }
    Some(())
}

impl Scene {
    /// بيانات اللوحات الجديدة بالواجهة
    pub fn panel(&self) -> String {
        let o = &self.objects[self.active];
        serde_json::json!({
            "report": self.report,
            "objects": self.objects.iter().map(|o| o.name.clone()).collect::<Vec<_>>(),
            "active": self.active,
            "actions": self.rig.actions.iter().map(|a| a.name.clone()).collect::<Vec<_>>(),
            "strips": self.rig.strips.iter().map(|s| serde_json::json!({"action": s.action, "start": s.start, "repeat": s.repeat, "speed": s.speed, "weight": s.weight, "add": s.add})).collect::<Vec<_>>(),
            "nla": self.rig.nla,
            "dual": self.rig.dual,
            "nodes": o.deform.nodes.iter().map(|n| serde_json::json!({"kind": n.kind, "amount": n.amount})).collect::<Vec<_>>(),
            "grade": self.stage.grade,
            "material": self.objects[self.active].mesh.paint.material(self.slot as u8).extra,
            "light": self.stage.light,
            "cursor": self.cursor,
            "shots": self.world.meta.shots.iter().map(|s| serde_json::json!({"name": s.name, "start": s.start, "end": s.end, "status": s.status})).collect::<Vec<_>>(),
            "title": self.world.meta.title,
            "author": self.world.meta.author,
            "note": self.world.meta.note,
            "shapes": o.deform.shapes.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
            "uv_sets": o.deform.uv_sets.len(),
            "attrs": o.deform.attrs.iter().map(|x| x.name.clone()).collect::<Vec<_>>(),
            "cad": o.deform.cad.len(),
            "shader": o.deform.shader.iter().map(|n| serde_json::json!({"kind": n.kind, "a": n.a, "b": n.b, "value": n.value})).collect::<Vec<_>>(),
            "source": o.deform.source,
            "translucency": o.deform.translucency,
            "instances": o.deform.instances.len(),
            "texres": paint::side(&o.mesh.paint.texture),
            "comp": self.world.meta.comp.iter().map(|c| serde_json::json!({"kind": c.0, "amount": c.1})).collect::<Vec<_>>(),
            "modes": o.deform.shapes.iter().map(|s| s.mode).collect::<Vec<_>>(),
            "slide": o.deform.slide,
        }).to_string()
    }
}
