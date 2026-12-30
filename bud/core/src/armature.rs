//! أوامر الهيكل والأوزان والتحريك على المشهد.
use crate::affine::M;
use crate::anim::{Action, Driver, Target};
use crate::math::*;
use crate::mesh::Mesh;
use crate::physics;
use crate::rig::{self, Bone, Constraint, Pose, Skin, World, PI};
use crate::scene::Scene;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Armature {
    pub bones: Vec<Bone>,
    pub pose: Vec<Pose>,
    pub actions: Vec<Action>,
    pub action: usize,
    pub active: usize,
    pub auto_key: bool,
    pub in_front: bool,
    pub motion_path: bool,
    /// التشويه بالهيكل شغال
    pub off: bool,
    pub library: Vec<(String, Vec<Pose>)>,
    pub clipboard: Vec<(String, Pose)>,
    pub sets: Vec<(String, Vec<usize>)>,
    pub hidden_groups: Vec<String>,
    /// شرائط NLA وتشغيلها
    pub strips: Vec<crate::motion::Strip>,
    pub nla: bool,
    /// تشويه الرباعي المزدوج (يحافظ على الحجم بالمفاصل)
    pub dual: bool,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Group {
    pub name: String,
    pub w: Vec<f32>,
    pub locked: bool,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Shape {
    pub name: String,
    pub pos: Vec<V3>,
    pub value: f32,
    /// 0 إضافة، 1 استبدال، 2 الأبعد يغلب، 3 طرح
    #[serde(default)]
    pub mode: u8,
}

/// بيانات التشويه والأشكال الخاصة بمجسم
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Deform {
    /// خصائص الهندسة وقيود الدقة وانزلاق الجلد
    pub attrs: Vec<crate::pro::Attr>,
    /// عقد الخامة، ومصدر الأصل المربوط
    pub shader: Vec<crate::graph::ShaderNode>,
    /// شفافية الضوء (نفاذه من الخلف)
    pub translucency: f32,
    /// نسخ خفيفة ترسم من نفس المجسم: (x, y, z, دوران، حجم)
    pub instances: Vec<[f32; 5]>,
    pub source: String,
    pub cad: Vec<crate::pro::Cad>,
    pub slide: f32,
    /// مجموعات UV محفوظة
    pub uv_sets: Vec<Vec<[f32; 2]>>,
    /// أشكال تصحيحية: (رقم الشكل، العظم، زاوية الامتلاء)
    pub drives: Vec<(usize, String, f32)>,
    /// الأصل الكامل وقت عرض تفاصيل أقل
    pub full: Option<Box<crate::sim::Base>>,
    /// مكدس المعدلات والأصل الي يتطبق عليه
    pub nodes: Vec<crate::sim::Node>,
    pub base_mesh: Option<crate::sim::Base>,
    /// نسخة مرتبطة: (رقم الأصل، الإزاحة، إصدار الأصل)
    pub link: Option<(u32, V3, u32)>,
    pub muscles: Vec<crate::motion::Muscle>,
    pub groups: Vec<Group>,
    pub group: usize,
    pub shapes: Vec<Shape>,
    /// الشكل الأساسي لما نعدل شكلاً بالنحت
    pub base: Vec<V3>,
    /// الشكل الي دا نعدله (رقمه+1)
    pub editing: usize,
    pub offset: V3,
    /// منحني يمشي عليه المجسم (رقمه، صفر = ماكو) ومكانه
    pub path: u32,
    pub path_t: f32,
    /// ما يتشوه بالهيكل
    pub free: bool,
    pub physics: physics::Settings,
}

const CACHE_LIMIT: usize = 100 * 1024 * 1024;

fn normals(m: &Mesh, pos: &[V3]) -> Vec<V3> {
    let mut nor = vec![[0.0f32; 3]; pos.len()];
    for t in &m.tris {
        let [a, b, c] = t.map(|v| pos[v as usize]);
        let f = cross(sub(b, a), sub(c, a));
        for &v in t {
            nor[v as usize] = add(nor[v as usize], f);
        }
    }
    nor.into_iter().map(norm).collect()
}

impl Armature {
    /// فحص الملف المحمل: الفهارس صحيحة وماكو حلقة آباء
    pub fn valid(&self) -> bool {
        let n = self.bones.len();
        n <= 1024 && self.bones.iter().enumerate().all(|(i, b)| {
            b.head.iter().chain(&b.tail).all(|x| x.is_finite())
                && b.parent.is_none_or(|p| p < n && p != i)
                && b.constraints.iter().all(|c| c.target.is_none_or(|t| t < n) && c.pole.is_none_or(|t| t < n))
        }) && (0..n).all(|i| {
            let (mut p, mut steps) = (self.bones[i].parent, 0);
            while let Some(x) = p {
                steps += 1;
                if steps > n { return false; }
                p = self.bones[x].parent;
            }
            true
        })
    }
}

const SIDES: [(&str, &str); 3] = [("يمين", "يسار"), (".R", ".L"), ("_R", "_L")];

/// اسم الجهة المقابلة
pub fn mirror_name(n: &str) -> Option<String> {
    for (a, b) in SIDES {
        if n.contains(a) {
            return Some(n.replacen(a, b, 1));
        }
        if n.contains(b) {
            return Some(n.replacen(b, a, 1));
        }
    }
    None
}

/// لكل رأس الرأس المقابل بالمحور X
fn mirror_map(m: &Mesh) -> Vec<Option<u32>> {
    let (lo, hi) = m.bounds();
    let r = dist(lo, hi) * 0.02;
    let mut near = Vec::new();
    m.pos.iter().map(|p| {
        let q = [-p[0], p[1], p[2]];
        m.within(q, r, &mut near);
        near.iter().copied().min_by(|&a, &b| dist(m.pos[a as usize], q).total_cmp(&dist(m.pos[b as usize], q)))
    }).collect()
}

fn group_index(d: &mut Deform, name: &str, n: usize) -> usize {
    let i = d.groups.iter().position(|g| g.name == name).unwrap_or_else(|| {
        d.groups.push(Group { name: name.into(), w: vec![0.0; n], locked: false });
        d.groups.len() - 1
    });
    d.groups[i].w.resize(n, 0.0);
    i
}

/// مجموع أوزان كل رأس = 1 (المقفولة ما تتغير)
fn normalize(d: &mut Deform, n: usize) {
    for v in 0..n {
        let locked: f32 = d.groups.iter().filter(|g| g.locked).filter_map(|g| g.w.get(v)).sum();
        let free: f32 = d.groups.iter().filter(|g| !g.locked).filter_map(|g| g.w.get(v)).sum();
        if free > 1e-6 {
            let k = (1.0 - locked).max(0.0) / free;
            for g in d.groups.iter_mut().filter(|g| !g.locked) {
                if let Some(w) = g.w.get_mut(v) {
                    *w *= k;
                }
            }
        }
    }
}

fn limit(d: &mut Deform, n: usize, max: usize) {
    let mut list: Vec<(f32, usize)> = Vec::new();
    for v in 0..n {
        list.clear();
        list.extend(d.groups.iter().enumerate().filter_map(|(i, g)| g.w.get(v).filter(|&&w| w > 0.0).map(|&w| (w, i))));
        if list.len() > max {
            list.sort_by(|a, b| b.0.total_cmp(&a.0));
            for &(_, i) in &list[max..] {
                if !d.groups[i].locked {
                    d.groups[i].w[v] = 0.0;
                }
            }
        }
    }
}

fn blur(m: &Mesh, w: &mut [f32], rounds: usize, k: f32) {
    let mut next = w.to_vec();
    for _ in 0..rounds {
        for v in 0..w.len().min(m.pos.len()) {
            let near = m.near.get(v);
            if !near.is_empty() {
                let avg = near.iter().map(|&u| w[u as usize]).sum::<f32>() / near.len() as f32;
                next[v] = w[v] + (avg - w[v]) * k;
            }
        }
        w.copy_from_slice(&next);
    }
}

fn bone(name: &str, parent: Option<usize>, head: V3, tail: V3, connected: bool) -> Bone {
    Bone { name: name.into(), parent, head, tail, connected, segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.12, ..Default::default() }
}

/// هياكل جاهزة داخل صندوق المجسم (lo، hi)
pub fn template(kind: &str, lo: V3, hi: V3) -> Vec<Bone> {
    let c = mul(add(lo, hi), 0.5);
    let (w, h) = ((hi[0] - lo[0]).max(0.2), (hi[1] - lo[1]).max(0.2));
    let at = |x: f32, y: f32, z: f32| [c[0] + x * w, lo[1] + y * h, c[2] + z * w];
    let mut b: Vec<Bone> = Vec::new();
    let mut add_bone = |name: &str, parent: Option<usize>, head: V3, tail: V3, con: bool| -> usize {
        b.push(bone(name, parent, head, tail, con));
        b.len() - 1
    };
    let torso = |add_bone: &mut dyn FnMut(&str, Option<usize>, V3, V3, bool) -> usize| {
        let hips = add_bone("الحوض", None, at(0.0, 0.47, 0.0), at(0.0, 0.54, 0.0), false);
        let spine = add_bone("العمود", Some(hips), at(0.0, 0.54, 0.0), at(0.0, 0.65, 0.0), true);
        let chest = add_bone("الصدر", Some(spine), at(0.0, 0.65, 0.0), at(0.0, 0.77, 0.0), true);
        let neck = add_bone("الرقبة", Some(chest), at(0.0, 0.77, 0.0), at(0.0, 0.83, 0.0), true);
        let head = add_bone("الراس", Some(neck), at(0.0, 0.83, 0.0), at(0.0, 0.99, 0.0), true);
        (hips, chest, head)
    };
    let arm = |add_bone: &mut dyn FnMut(&str, Option<usize>, V3, V3, bool) -> usize, chest: Option<usize>, side: f32, n: &str, fingers: bool| {
        let shoulder = add_bone(&format!("الكتف {n}"), chest, at(0.04 * side, 0.75, 0.0), at(0.14 * side, 0.75, 0.0), false);
        let upper = add_bone(&format!("العضد {n}"), Some(shoulder), at(0.14 * side, 0.75, 0.0), at(0.29 * side, 0.63, -0.02), true);
        let fore = add_bone(&format!("الساعد {n}"), Some(upper), at(0.29 * side, 0.63, -0.02), at(0.42 * side, 0.51, 0.0), true);
        let hand = add_bone(&format!("الكف {n}"), Some(fore), at(0.42 * side, 0.51, 0.0), at(0.47 * side, 0.46, 0.0), true);
        if fingers {
            for (i, f) in ["إبهام", "سبابة", "وسطى", "بنصر", "خنصر"].iter().enumerate() {
                let z = 0.05 - i as f32 * 0.025;
                let mut parent = hand;
                let mut from = at(0.47 * side, 0.46, z);
                for j in 0..3 {
                    let to = at((0.47 + 0.022 * (j + 1) as f32) * side, 0.46 - 0.02 * (j + 1) as f32, z);
                    parent = add_bone(&format!("{f} {} {n}", j + 1), Some(parent), from, to, j > 0);
                    from = to;
                }
            }
        }
    };
    let leg = |add_bone: &mut dyn FnMut(&str, Option<usize>, V3, V3, bool) -> usize, hips: Option<usize>, side: f32, n: &str| {
        let thigh = add_bone(&format!("الفخذ {n}"), hips, at(0.1 * side, 0.47, 0.0), at(0.11 * side, 0.26, 0.02), false);
        let shin = add_bone(&format!("الساق {n}"), Some(thigh), at(0.11 * side, 0.26, 0.02), at(0.11 * side, 0.05, 0.0), true);
        let foot = add_bone(&format!("القدم {n}"), Some(shin), at(0.11 * side, 0.05, 0.0), at(0.11 * side, 0.01, 0.09), true);
        add_bone(&format!("الأصابع {n}"), Some(foot), at(0.11 * side, 0.01, 0.09), at(0.11 * side, 0.01, 0.15), true);
    };
    let face = |add_bone: &mut dyn FnMut(&str, Option<usize>, V3, V3, bool) -> usize, head: Option<usize>| {
        add_bone("الفك", head, at(0.0, 0.87, 0.02), at(0.0, 0.84, 0.14), false);
        let back = add_bone("اللسان 1", head, at(0.0, 0.858, 0.04), at(0.0, 0.858, 0.08), false);
        add_bone("اللسان 2", Some(back), at(0.0, 0.858, 0.08), at(0.0, 0.858, 0.12), true);
        add_bone("الشفة العليا", head, at(0.0, 0.875, 0.1), at(0.0, 0.875, 0.15), false);
        add_bone("الشفة السفلى", head, at(0.0, 0.855, 0.1), at(0.0, 0.855, 0.15), false);
        for (side, n) in [(1.0f32, "يمين"), (-1.0, "يسار")] {
            add_bone(&format!("العين {n}"), head, at(0.04 * side, 0.92, 0.07), at(0.04 * side, 0.92, 0.13), false);
            add_bone(&format!("الحاجب {n}"), head, at(0.02 * side, 0.945, 0.11), at(0.07 * side, 0.945, 0.11), false);
            add_bone(&format!("زاوية الفم {n}"), head, at(0.03 * side, 0.865, 0.11), at(0.05 * side, 0.865, 0.11), false);
        }
    };
    match kind {
        "human" => {
            let (hips, chest, _) = torso(&mut add_bone);
            for (side, n) in [(1.0, "يمين"), (-1.0, "يسار")] {
                arm(&mut add_bone, Some(chest), side, n, false);
                leg(&mut add_bone, Some(hips), side, n);
            }
        }
        "torso" => { torso(&mut add_bone); }
        "quadruped" | "creature" => {
            let hips = add_bone("الحوض", None, at(0.0, 0.6, -0.3), at(0.0, 0.62, -0.18), false);
            let spine = add_bone("العمود", Some(hips), at(0.0, 0.62, -0.18), at(0.0, 0.63, 0.02), true);
            let chest = add_bone("الصدر", Some(spine), at(0.0, 0.63, 0.02), at(0.0, 0.64, 0.22), true);
            let neck = add_bone("الرقبة", Some(chest), at(0.0, 0.64, 0.22), at(0.0, 0.8, 0.34), true);
            let head = add_bone("الراس", Some(neck), at(0.0, 0.8, 0.34), at(0.0, 0.84, 0.5), true);
            let mut tail = add_bone("الذيل 1", Some(hips), at(0.0, 0.6, -0.3), at(0.0, 0.64, -0.38), false);
            for i in 0..2 {
                let k = i as f32;
                tail = add_bone(&format!("الذيل {}", i + 2), Some(tail), at(0.0, 0.64 + 0.05 * k, -0.38 - 0.07 * k), at(0.0, 0.69 + 0.05 * k, -0.45 - 0.07 * k), true);
            }
            for (side, n) in [(1.0f32, "يمين"), (-1.0, "يسار")] {
                for (part, root, z) in [("أمامية", chest, 0.18), ("خلفية", hips, -0.27)] {
                    let x = 0.22 * side;
                    let a = add_bone(&format!("فخذ {part} {n}"), Some(root), at(x, 0.56, z), at(x, 0.32, z + 0.03), false);
                    let b = add_bone(&format!("ساق {part} {n}"), Some(a), at(x, 0.32, z + 0.03), at(x, 0.07, z - 0.02), true);
                    add_bone(&format!("قدم {part} {n}"), Some(b), at(x, 0.07, z - 0.02), at(x, 0.02, z + 0.06), true);
                }
                add_bone(&format!("الأذن {n}"), Some(head), at(0.07 * side, 0.87, 0.36), at(0.1 * side, 0.97, 0.34), false);
                if kind == "creature" {
                    let w = add_bone(&format!("الجناح {n}"), Some(chest), at(0.12 * side, 0.7, 0.1), at(0.35 * side, 0.85, 0.02), false);
                    add_bone(&format!("طرف الجناح {n}"), Some(w), at(0.35 * side, 0.85, 0.02), at(0.5 * side, 0.75, -0.1), true);
                }
            }
        }
        "bird" => {
            let hips = add_bone("الحوض", None, at(0.0, 0.45, -0.1), at(0.0, 0.52, 0.02), false);
            let chest = add_bone("الصدر", Some(hips), at(0.0, 0.52, 0.02), at(0.0, 0.62, 0.14), true);
            let neck = add_bone("الرقبة", Some(chest), at(0.0, 0.62, 0.14), at(0.0, 0.78, 0.18), true);
            let head = add_bone("الراس", Some(neck), at(0.0, 0.78, 0.18), at(0.0, 0.88, 0.22), true);
            add_bone("المنقار", Some(head), at(0.0, 0.82, 0.24), at(0.0, 0.8, 0.38), false);
            add_bone("الذيل", Some(hips), at(0.0, 0.45, -0.1), at(0.0, 0.42, -0.42), false);
            for (side, n) in [(1.0f32, "يمين"), (-1.0, "يسار")] {
                let a = add_bone(&format!("العضد {n}"), Some(chest), at(0.1 * side, 0.6, 0.05), at(0.25 * side, 0.62, 0.0), false);
                let b = add_bone(&format!("الساعد {n}"), Some(a), at(0.25 * side, 0.62, 0.0), at(0.38 * side, 0.6, -0.04), true);
                add_bone(&format!("ريش الجناح {n}"), Some(b), at(0.38 * side, 0.6, -0.04), at(0.5 * side, 0.55, -0.12), true);
                let t = add_bone(&format!("الفخذ {n}"), Some(hips), at(0.08 * side, 0.4, -0.02), at(0.09 * side, 0.22, 0.04), false);
                let s = add_bone(&format!("الساق {n}"), Some(t), at(0.09 * side, 0.22, 0.04), at(0.09 * side, 0.05, -0.02), true);
                add_bone(&format!("القدم {n}"), Some(s), at(0.09 * side, 0.05, -0.02), at(0.09 * side, 0.01, 0.12), true);
            }
        }
        "mechanical" => {
            // ذراع آلية: قاعدة ومفصلين وفكين
            let base = add_bone("القاعدة", None, at(0.0, 0.02, 0.0), at(0.0, 0.14, 0.0), false);
            let a = add_bone("الذراع 1", Some(base), at(0.0, 0.14, 0.0), at(0.0, 0.5, 0.0), true);
            let b = add_bone("الذراع 2", Some(a), at(0.0, 0.5, 0.0), at(0.3, 0.72, 0.0), true);
            let c = add_bone("المعصم الآلي", Some(b), at(0.3, 0.72, 0.0), at(0.42, 0.72, 0.0), true);
            for (side, n) in [(1.0f32, "1"), (-1.0, "2")] {
                add_bone(&format!("الفك {n}"), Some(c), at(0.42, 0.72, 0.03 * side), at(0.52, 0.72, 0.05 * side), false);
            }
        }
        "limb" => arm(&mut add_bone, None, 1.0, "يمين", false),
        "fingers" => arm(&mut add_bone, None, 1.0, "يمين", true),
        _ => face(&mut add_bone, None),
    }
    b
}

impl Scene {
    pub fn arm_world<R>(&self, f: impl FnOnce(&World) -> R) -> R {
        let curve = |id: u32, t: f32| self.objects.iter().find(|o| o.id == id).and_then(|o| o.mesh.curve.as_ref()).map(|c| c.along(t));
        let action = |code: usize, u: f32| {
            let (index, bone) = (code / 1000, code % 1000);
            let a = self.rig.actions.get(index)?;
            let end = a.channels.iter().filter_map(|c| c.keys.last()).map(|k| k.t).fold(0.0, f32::max);
            let mut p = *self.rig.pose.get(bone)?;
            for prop in 0..9 {
                if let Some(v) = a.value(Target { kind: 0, id: bone as u32, prop }, u * end, 0) {
                    p.set(prop, v);
                }
            }
            Some(p)
        };
        f(&World { curve: &curve, action: &action })
    }

    /// تحويلات العظام بالوضعية المعطاة
    pub fn bone_matrices(&self, pose: &[Pose]) -> Vec<M> {
        self.arm_world(|w| rig::evaluate(&self.rig.bones, pose, w))
    }

    /// يعيد حساب الأشكال المشوهة المعروضة
    pub fn update_pose(&mut self) {
        self.rig.pose.resize(self.rig.bones.len(), Pose::default());
        let show = !self.show_rest;
        let resting = self.rig.pose.iter().all(|p| p.loc == [0.0; 3] && p.rot == [0.0; 3] && p.scale == [1.0; 3])
            && self.rig.bones.iter().all(|b| b.constraints.is_empty());
        let skin = (show && !resting && !self.rig.off).then(|| {
            let mut pose = self.rig.pose.clone();
            for (i, b) in self.rig.bones.iter().enumerate() {
                if let Some(src) = self.rig.bones.iter().position(|x| !b.twist_of.is_empty() && x.name == b.twist_of) {
                    pose[i].rot[1] += pose[src].rot[1] * b.twist;
                }
            }
            let mats = self.bone_matrices(&pose);
            Skin::new(&self.rig.bones, &mats)
        });
        let curves: Vec<(u32, crate::curve::Curve)> = self.objects.iter().filter_map(|o| o.mesh.curve.as_ref().map(|c| (o.id, (**c).clone()))).collect();
        for o in &mut self.objects {
            let d = &o.deform;
            let n = o.mesh.pos.len();
            // نتيجة الفيزياء المخزنة تغلب على الهيكل
            let baked = o.cache.get(self.stage.frame as usize).or(o.cache.last()).filter(|c| show && c.len() == n);
            if let Some(c) = baked {
                let pos = c.clone();
                let nor = normals(&o.mesh, &pos);
                o.posed = Some((pos, nor));
                o.version += 1;
                continue;
            }
            // الأشكال التصحيحية تاخذ قوتها من انثناء عظمها
            let driven = |i: usize, own: f32| {
                d.drives.iter().find(|x| x.0 == i).and_then(|x| {
                    let b = self.rig.bones.iter().position(|b| b.name == x.1)?;
                    let r = self.rig.pose.get(b)?.rot;
                    let angle = r[0].abs().max(r[2].abs());
                    Some((angle / x.2.abs()).clamp(0.0, 1.0))
                }).unwrap_or(own)
            };
            let shapes: Vec<(&Shape, f32)> = d.shapes.iter().enumerate().filter(|(_, s)| s.pos.len() == n)
                .map(|(i, s)| (s, driven(i, s.value))).filter(|x| x.1.abs() > 1e-4).collect();
            let along = curves.iter().find(|c| c.0 == d.path).map(|c| sub(c.1.along(d.path_t), c.1.along(0.0)));
            let offset = add(d.offset, along.unwrap_or([0.0; 3]));
            let bound: Vec<(usize, &[f32])> = match &skin {
                Some(_) if !d.free => d.groups.iter().filter(|g| g.w.len() == n)
                    .filter_map(|g| self.rig.bones.iter().position(|b| b.name == g.name && b.kind == 0).map(|i| (i, g.w.as_slice()))).collect(),
                _ => Vec::new(),
            };
            let envelopes: Vec<usize> = if skin.is_some() && !d.free {
                (0..self.rig.bones.len()).filter(|&i| self.rig.bones[i].envelope).collect()
            } else {
                Vec::new()
            };
            let wave = d.nodes.iter().filter(|x| x.kind == 8).map(|x| x.amount).next();
            let moves = show && (wave.is_some() || !shapes.is_empty() || offset != [0.0; 3] || !bound.is_empty() || !envelopes.is_empty());
            if !moves {
                if o.posed.take().is_some() {
                    o.version += 1;
                }
                continue;
            }
            let mut pos = o.mesh.pos.clone();
            for &(s, value) in &shapes {
                for v in 0..n {
                    let delta = sub(s.pos[v], o.mesh.pos[v]);
                    pos[v] = match s.mode {
                        1 => lerp(pos[v], s.pos[v], value.clamp(0.0, 1.0)),
                        2 if len(mul(delta, value)) <= len(sub(pos[v], o.mesh.pos[v])) => pos[v],
                        2 => add(o.mesh.pos[v], mul(delta, value)),
                        3 => sub(pos[v], mul(delta, value)),
                        _ => add(pos[v], mul(delta, value)),
                    };
                }
            }
            if let Some(skin) = &skin {
                let quats = self.rig.dual.then(|| skin.quats());
                for v in 0..n {
                    let p = pos[v];
                    let (mut sum, mut total) = ([0.0; 3], 0.0);
                    for &(i, w) in &bound {
                        if w[v] > 1e-4 {
                            sum = add(sum, mul(skin.apply(i, p), w[v]));
                            total += w[v];
                        }
                    }
                    for &i in &envelopes {
                        let b = &self.rig.bones[i];
                        if bound.iter().any(|x| x.0 == i) {
                            continue;
                        }
                        let w = (2.0 - rig::segment_distance(b, p) / b.radius.max(0.01)).clamp(0.0, 1.0);
                        if w > 0.0 {
                            sum = add(sum, mul(skin.apply(i, p), w));
                            total += w;
                        }
                    }
                    if total > 1e-4 {
                        // الوزن الناقص عن واحد يبقي جزء من الأصل
                        pos[v] = if total < 1.0 { add(sum, mul(p, 1.0 - total)) } else { mul(sum, 1.0 / total) };
                    }
                    if let (Some(q), true) = (&quats, total > 1e-4) {
                        if let Some(r) = skin.blend_dual(q, &bound, v, p) {
                            let rest = (1.0 - total).max(0.0);
                            pos[v] = add(mul(r, 1.0 - rest), mul(p, rest));
                        }
                    }
                }
                if d.slide > 0.0 {
                    // انزلاق الجلد: الرؤوس تتوزع على السطح حول المفصل بدون ما ينكمش
                    for _ in 0..3 {
                        let from = pos.clone();
                        for v in 0..n {
                            let near = o.mesh.near.get(v);
                            if near.is_empty() {
                                continue;
                            }
                            let avg = mul(near.iter().fold([0.0; 3], |x, &u| add(x, from[u as usize])), 1.0 / near.len() as f32);
                            let mut nor = [0.0; 3];
                            for &f in o.mesh.faces.get(v) {
                                let t = o.mesh.tris[f as usize].map(|i| from[i as usize]);
                                nor = add(nor, cross(sub(t[1], t[0]), sub(t[2], t[0])));
                            }
                            let nor = norm(nor);
                            let step = sub(avg, from[v]);
                            pos[v] = add(from[v], mul(sub(step, mul(nor, dot(step, nor))), d.slide));
                        }
                    }
                }
                if !d.muscles.is_empty() {
                    bulge(&self.rig.bones, skin, &d.muscles, o.mesh.pos.as_slice(), o.mesh.nor.as_slice(), &mut pos);
                }
            }
            for p in &mut pos {
                *p = add(*p, offset);
            }
            if let Some(amount) = wave {
                let t = self.stage.frame as f32 * 0.25;
                for p in &mut pos {
                    p[1] += amount * ((p[0] * 3.0 + t).sin() + (p[2] * 2.3 + t * 1.3).sin()) * 0.5;
                }
            }
            let nor = normals(&o.mesh, &pos);
            o.posed = Some((pos, nor));
            o.version += 1;
        }
    }

    /// يطبق الحركة الحالية على الوضعية والأشكال والأضواء بالإطار
    pub fn animate(&mut self, t: f32) {
        let nla = self.rig.nla && !self.rig.strips.is_empty();
        if nla {
            self.animate_strips(t);
        }
        let Some(action) = self.rig.actions.get(self.rig.action) else { return };
        let values: Vec<(Target, f32)> = action.channels.iter().filter(|c| !nla || c.target.kind != 0).filter_map(|c| action.value(c.target, t, 0).map(|v| (c.target, v))).collect();
        for (k, v) in values {
            self.put(k, v);
        }
    }

    fn put(&mut self, k: Target, v: f32) {
        let i = k.id as usize;
        match k.kind {
            0 => {
                if k.prop < 9 {
                    if let Some(p) = self.rig.pose.get_mut(i) {
                        p.set(k.prop, v);
                    }
                } else if let Some(c) = self.rig.bones.get_mut(i).and_then(|b| b.constraints.get_mut(k.prop as usize - 9)) {
                    c.influence = v.clamp(0.0, 1.0);
                }
            }
            1 | 2 => {
                if let Some(o) = self.objects.iter_mut().find(|o| o.id == k.id) {
                    if k.kind == 2 {
                        if let Some(s) = o.deform.shapes.get_mut(k.prop as usize) {
                            s.value = v;
                        }
                    } else if k.prop < 3 {
                        o.deform.offset[k.prop as usize] = v;
                    } else {
                        o.deform.path_t = v.clamp(0.0, 1.0);
                    }
                }
            }
            _ => {
                if let Some(l) = self.stage.lights.get_mut(i) {
                    match k.prop {
                        0..=2 => l.pos[k.prop as usize] = v,
                        3 => l.power = v.max(0.0),
                        4..=6 => l.color[k.prop as usize - 4] = v.clamp(0.0, 1.0),
                        _ => {}
                    }
                }
            }
        }
    }

    fn get(&self, k: Target) -> f32 {
        let i = k.id as usize;
        match k.kind {
            0 if k.prop < 9 => self.rig.pose.get(i).map_or(0.0, |p| p.get(k.prop)),
            0 => self.rig.bones.get(i).and_then(|b| b.constraints.get(k.prop as usize - 9)).map_or(0.0, |c| c.influence),
            1 => self.objects.iter().find(|o| o.id == k.id).map_or(0.0, |o| if k.prop < 3 { o.deform.offset[k.prop as usize] } else { o.deform.path_t }),
            2 => self.objects.iter().find(|o| o.id == k.id).and_then(|o| o.deform.shapes.get(k.prop as usize)).map_or(0.0, |s| s.value),
            _ => self.stage.lights.get(i).map_or(0.0, |l| match k.prop { 0..=2 => l.pos[k.prop as usize], 3 => l.power, _ => l.color[(k.prop as usize - 4).min(2)] }),
        }
    }

    fn action_mut(&mut self) -> &mut Action {
        if self.rig.actions.is_empty() {
            self.rig.actions.push(Action::new("حركة 1".into()));
        }
        self.rig.action = self.rig.action.min(self.rig.actions.len() - 1);
        &mut self.rig.actions[self.rig.action]
    }

    fn key_targets(&mut self, targets: &[Target]) {
        let t = self.stage.frame as f32;
        let values: Vec<(Target, f32)> = targets.iter().map(|&k| (k, self.get(k))).collect();
        let a = self.action_mut();
        for (k, v) in values {
            a.channel(k).set(t, v);
        }
    }

    fn selected_bones(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.rig.bones.len()).filter(|&i| self.rig.bones[i].selected).collect();
        if v.is_empty() && self.rig.active < self.rig.bones.len() {
            v.push(self.rig.active);
        }
        v
    }

    /// العظم المحدد الثاني (غير النشط) يصير هدفاً
    fn other_bone(&self) -> Option<usize> {
        (0..self.rig.bones.len()).find(|&i| i != self.rig.active && self.rig.bones[i].selected)
    }

    fn auto_key(&mut self, bones: &[usize], props: std::ops::Range<u8>) {
        if self.rig.auto_key {
            let list: Vec<Target> = bones.iter().flat_map(|&b| props.clone().map(move |prop| Target { kind: 0, id: b as u32, prop })).collect();
            self.key_targets(&list);
        }
    }

    fn delete_bones(&mut self, drop: &HashSet<usize>) {
        let mut map = vec![None; self.rig.bones.len()];
        let mut kept = 0;
        for i in 0..self.rig.bones.len() {
            if !drop.contains(&i) {
                map[i] = Some(kept);
                kept += 1;
            }
        }
        let old = std::mem::take(&mut self.rig.bones);
        let poses = std::mem::take(&mut self.rig.pose);
        for (i, mut b) in old.clone().into_iter().enumerate() {
            if map[i].is_none() {
                continue;
            }
            // الابن يصعد لأقرب جد باقي
            let mut p = b.parent;
            while let Some(x) = p {
                if map[x].is_some() { break; }
                p = old[x].parent;
                b.connected = false;
            }
            b.parent = p.and_then(|x| map[x]);
            for c in &mut b.constraints {
                c.target = c.target.and_then(|t| map.get(t).copied().flatten());
                c.pole = c.pole.and_then(|t| map.get(t).copied().flatten());
            }
            self.rig.bones.push(b);
            self.rig.pose.push(poses.get(i).copied().unwrap_or_default());
        }
        for a in &mut self.rig.actions {
            a.channels.retain_mut(|c| {
                if c.target.kind != 0 {
                    return true;
                }
                match map.get(c.target.id as usize).copied().flatten() {
                    Some(n) => { c.target.id = n as u32; true }
                    None => false,
                }
            });
        }
        // المكتبة والمجموعات المحفوظة ترتيبها تغير
        self.rig.library.clear();
        self.rig.sets.clear();
        self.rig.active = 0;
    }

    /// أوزان تلقائية حسب القرب من العظام
    fn auto_weights(&mut self, only_active: bool) {
        let bones: Vec<Bone> = self.rig.bones.clone();
        let deform: Vec<usize> = (0..bones.len()).filter(|&i| bones[i].kind == 0).collect();
        if deform.is_empty() {
            return;
        }
        let active = self.active;
        for (index, o) in self.objects.iter_mut().enumerate() {
            if (only_active && index != active) || !o.visible || o.mesh.curve.is_some() {
                continue;
            }
            let n = o.mesh.pos.len();
            let mut w = vec![vec![0.0f32; n]; deform.len()];
            for v in 0..n {
                let p = o.mesh.pos[v];
                let d: Vec<f32> = deform.iter().map(|&i| rig::segment_distance(&bones[i], p)).collect();
                let near = d.iter().copied().fold(f32::MAX, f32::min).max(1e-3);
                for (k, x) in d.iter().enumerate() {
                    let q = (near / x.max(1e-3)).powi(6);
                    w[k][v] = if q > 0.05 { q } else { 0.0 };
                }
            }
            o.deform.groups.retain(|g| !deform.iter().any(|&i| bones[i].name == g.name));
            for (k, &i) in deform.iter().enumerate() {
                if w[k].iter().any(|&x| x > 0.0) {
                    o.deform.groups.push(Group { name: bones[i].name.clone(), w: std::mem::take(&mut w[k]), locked: false });
                }
            }
            normalize(&mut o.deform, n);
            for g in &mut o.deform.groups {
                blur(&o.mesh, &mut g.w, 4, 0.6);
            }
            limit(&mut o.deform, n, 4);
            normalize(&mut o.deform, n);
        }
    }

    /// فرشاة الأوزان على المجموعة النشطة (أو عظم النشط)
    pub fn weight_dab(&mut self, p: V3, radius: f32, strength: f32, add_weight: bool) -> bool {
        let name = self.rig.bones.get(self.rig.active).map(|b| b.name.clone());
        let o = &mut self.objects[self.active];
        let n = o.mesh.pos.len();
        let name = name.or_else(|| o.deform.groups.get(o.deform.group).map(|g| g.name.clone())).unwrap_or_else(|| "مجموعة".into());
        let g = group_index(&mut o.deform, &name, n);
        o.deform.group = g;
        if o.deform.groups[g].locked {
            return false;
        }
        let mut verts = Vec::new();
        o.mesh.within(p, radius, &mut verts);
        let target = if add_weight { 1.0 } else { 0.0 };
        for &v in &verts {
            let fall = 1.0 - (dist(o.mesh.pos[v as usize], p) / radius).powi(2);
            let w = &mut o.deform.groups[g].w[v as usize];
            *w += (target - *w) * (strength * fall).clamp(0.0, 1.0);
        }
        o.version += 1;
        !verts.is_empty()
    }

    fn weights_command(&mut self, name: &str, a: &[f32]) -> bool {
        let bone_name = self.rig.bones.get(self.rig.active).map(|b| (b.name.clone(), b.head, b.tail));
        match name {
            "weight_auto" => { self.auto_weights(false); return true; }
            "weight_transfer" => {
                // من المجسم النشط لكل المجسمات الثانية بأقرب رأس
                let source = self.objects[self.active].mesh.clone();
                let groups = self.objects[self.active].deform.groups.clone();
                if groups.is_empty() { return false; }
                let (lo, hi) = source.bounds();
                let mut near = Vec::new();
                for (i, o) in self.objects.iter_mut().enumerate() {
                    if i == self.active || !o.visible { continue; }
                    let n = o.mesh.pos.len();
                    let map: Vec<usize> = o.mesh.pos.iter().map(|&p| {
                        let mut r = dist(lo, hi) / 40.0;
                        loop {
                            source.within(p, r, &mut near);
                            if !near.is_empty() || r > dist(lo, hi) * 8.0 { break; }
                            r *= 2.0;
                        }
                        near.iter().copied().min_by(|&x, &y| dist(source.pos[x as usize], p).total_cmp(&dist(source.pos[y as usize], p))).unwrap_or(0) as usize
                    }).collect();
                    for g in &groups {
                        let k = group_index(&mut o.deform, &g.name, n);
                        for v in 0..n {
                            o.deform.groups[k].w[v] = g.w.get(map[v]).copied().unwrap_or(0.0);
                        }
                    }
                }
                return true;
            }
            _ => {}
        }
        let picked: Vec<u32> = self.picked_verts();
        let o = &mut self.objects[self.active];
        let n = o.mesh.pos.len();
        let d = &mut o.deform;
        for g in &mut d.groups {
            g.w.resize(n, 0.0);
        }
        d.group = d.group.min(d.groups.len().saturating_sub(1));
        match name {
            "group_new" => {
                let base = bone_name.map(|b| b.0).filter(|x| !d.groups.iter().any(|g| &g.name == x));
                let label = base.unwrap_or_else(|| format!("مجموعة {}", d.groups.len() + 1));
                d.group = group_index(d, &label, n);
            }
            "weight_empty" => {
                for b in self.rig.bones.iter().filter(|b| b.kind == 0) {
                    group_index(d, &b.name, n);
                }
            }
            "group_pick" => d.group = (a.first().copied().unwrap_or(0.0) as usize).min(d.groups.len().saturating_sub(1)),
            "group_delete" => { if !d.groups.is_empty() { d.groups.remove(d.group); } }
            "group_lock" => { if let Some(g) = d.groups.get_mut(d.group) { g.locked = !g.locked; } }
            "group_assign" | "group_remove" => {
                let Some(g) = d.groups.get_mut(d.group).filter(|g| !g.locked) else { return false };
                let value = if name == "group_assign" { a.first().copied().unwrap_or(1.0) } else { 0.0 };
                for &v in &picked {
                    g.w[v as usize] = value;
                }
            }
            "group_select" => {
                let Some(g) = d.groups.get(d.group) else { return false };
                self.picked = (0..n as u32).filter(|&v| g.w[v as usize] > 0.01).collect();
                o.version += 1;
                return true;
            }
            "weight_gradient" => {
                let Some((label, head, tail)) = bone_name else { return false };
                let k = group_index(d, &label, n);
                let axis = sub(tail, head);
                for v in 0..n {
                    let u = dot(sub(o.mesh.pos[v], head), axis) / dot(axis, axis).max(1e-9);
                    d.groups[k].w[v] = (1.0 - u).clamp(0.0, 1.0);
                }
                d.group = k;
            }
            "weight_blur" => { let i = d.group; if let Some(g) = d.groups.get_mut(i).filter(|g| !g.locked) { blur(&o.mesh, &mut g.w, 3, 0.8); } }
            "weight_smooth" => { for g in d.groups.iter_mut().filter(|g| !g.locked) { blur(&o.mesh, &mut g.w, 2, 0.5); } }
            "weight_normalize" => normalize(d, n),
            "weight_clean" => { for g in d.groups.iter_mut().filter(|g| !g.locked) { for w in &mut g.w { if *w < 0.05 { *w = 0.0; } } } }
            "weight_limit" => limit(d, n, (a.first().copied().unwrap_or(4.0) as usize).clamp(1, 8)),
            "weight_mirror" => {
                let map = mirror_map(&o.mesh);
                let Some(g) = d.groups.get(d.group).cloned() else { return false };
                let other = mirror_name(&g.name).unwrap_or_else(|| g.name.clone());
                let k = group_index(d, &other, n);
                let same = other == g.name;
                for v in 0..n {
                    // بنفس المجموعة: نصف X الموجب ينسخ للسالب
                    if same && o.mesh.pos[v][0] > 0.0 { continue; }
                    d.groups[k].w[v] = map[v].map_or(0.0, |m| g.w[m as usize]);
                }
            }
            _ => return false,
        }
        o.version += 1;
        true
    }

    fn bone_command(&mut self, name: &str, a: &[f32]) -> bool {
        let arg = |i: usize, d: f32| a.get(i).copied().unwrap_or(d);
        let n = self.rig.bones.len();
        let active = self.rig.active.min(n.saturating_sub(1));
        let fresh = |bones: &[Bone]| (1..).map(|i| format!("عظم {i}")).find(|x| !bones.iter().any(|b| &b.name == x)).unwrap();
        let select = |bones: &mut Vec<Bone>, i: usize| { for (k, b) in bones.iter_mut().enumerate() { b.selected = k == i; } };
        match name {
            "bone_add" => {
                let label = fresh(&self.rig.bones);
                let x = 0.2 * n as f32 % 1.0;
                self.rig.bones.push(bone(&label, None, [x, -0.5, 0.0], [x, 0.0, 0.0], false));
                self.rig.active = n;
                select(&mut self.rig.bones, n);
            }
            "bone_extrude" if n > 0 => {
                let label = fresh(&self.rig.bones);
                let b = &self.rig.bones[active];
                let tail = add(b.tail, sub(b.tail, b.head));
                let head = b.tail;
                self.rig.bones.push(bone(&label, Some(active), head, tail, true));
                self.rig.active = n;
                select(&mut self.rig.bones, n);
            }
            "bone_subdivide" if n > 0 => {
                let label = fresh(&self.rig.bones);
                let b = self.rig.bones[active].clone();
                let mid = lerp(b.head, b.tail, 0.5);
                self.rig.bones[active].tail = mid;
                for c in &mut self.rig.bones {
                    if c.parent == Some(active) { c.parent = Some(n); }
                }
                self.rig.bones.push(bone(&label, Some(active), mid, b.tail, true));
            }
            "bone_delete" if n > 0 => {
                let drop: HashSet<usize> = self.selected_bones().into_iter().collect();
                self.delete_bones(&drop);
            }
            "bone_clear" => {
                let drop: HashSet<usize> = (0..n).collect();
                self.delete_bones(&drop);
            }
            "bone_pick" => {
                let i = arg(0, 0.0) as usize;
                if i >= n { return false; }
                if arg(1, 0.0) > 0.5 {
                    self.rig.bones[i].selected = !self.rig.bones[i].selected;
                } else {
                    select(&mut self.rig.bones, i);
                }
                self.rig.active = i;
            }
            "bone_select_all" => { let on = !self.rig.bones.iter().all(|b| b.selected); for b in &mut self.rig.bones { b.selected = on; } }
            "bone_head" | "bone_tail" | "bone_move" if n > 0 => {
                let d = [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)];
                let old_tail = self.rig.bones[active].tail;
                let b = &mut self.rig.bones[active];
                if name != "bone_tail" {
                    b.head = add(b.head, d);
                    b.connected = false;
                }
                if name != "bone_head" {
                    b.tail = add(b.tail, d);
                }
                let new_tail = b.tail;
                if dist(old_tail, new_tail) > 0.0 {
                    for c in self.rig.bones.iter_mut().filter(|c| c.parent == Some(active) && c.connected) {
                        c.head = new_tail;
                    }
                }
            }
            "bone_parent" if n > 1 => {
                let connect = arg(0, 0.0) > 0.5;
                for i in self.selected_bones() {
                    if i == active || rig::is_ancestor(&self.rig.bones, i, active) { continue; }
                    self.rig.bones[i].parent = Some(active);
                    self.rig.bones[i].connected = connect;
                    if connect {
                        let (tail, head) = (self.rig.bones[active].tail, self.rig.bones[i].head);
                        self.rig.bones[i].head = tail;
                        self.rig.bones[i].tail = add(self.rig.bones[i].tail, sub(tail, head));
                    }
                }
            }
            "bone_unparent" => { for i in self.selected_bones() { self.rig.bones[i].parent = None; self.rig.bones[i].connected = false; } }
            "bone_mirror" => {
                for i in self.selected_bones() {
                    let mut b = self.rig.bones[i].clone();
                    let label = mirror_name(&b.name).unwrap_or_else(|| format!("{} يسار", b.name));
                    if !b.name.contains("يمين") && mirror_name(&b.name).is_none() {
                        self.rig.bones[i].name = format!("{} يمين", b.name);
                    }
                    if self.rig.bones.iter().any(|x| x.name == label) { continue; }
                    b.name = label;
                    b.head[0] = -b.head[0];
                    b.tail[0] = -b.tail[0];
                    b.roll = -b.roll;
                    b.selected = false;
                    b.parent = b.parent.map(|p| {
                        mirror_name(&self.rig.bones[p].name).and_then(|m| self.rig.bones.iter().position(|x| x.name == m)).unwrap_or(p)
                    });
                    b.constraints.clear();
                    self.rig.bones.push(b);
                }
            }
            "bone_set" => {
                let v = arg(1, 0.0);
                for i in self.selected_bones() {
                    let b = &mut self.rig.bones[i];
                    match arg(0, 0.0) as u32 {
                        0 => b.roll = v,
                        1 => b.kind = (v as u8).min(2),
                        2 => b.segments = (v as u32).clamp(1, 32),
                        3 => b.ease_in = v.clamp(0.0, 3.0),
                        4 => b.ease_out = v.clamp(0.0, 3.0),
                        5 => b.envelope = v > 0.5,
                        6 => b.radius = v.clamp(0.01, 2.0),
                        7 => b.shape = (v as u8).min(4),
                        8 => b.connected = v > 0.5 && b.parent.is_some(),
                        9 => b.hidden = v > 0.5,
                        _ => return false,
                    }
                }
            }
            "bone_group" => {
                const GROUPS: [&str; 5] = ["", "الجسم", "الأطراف", "الوجه", "التحكم"];
                for i in self.selected_bones() {
                    self.rig.bones[i].group = GROUPS[(arg(0, 0.0) as usize).min(4)].into();
                }
            }
            "bone_group_toggle" => {
                const GROUPS: [&str; 5] = ["", "الجسم", "الأطراف", "الوجه", "التحكم"];
                let g = GROUPS[(arg(0, 0.0) as usize).min(4)].to_string();
                if let Some(i) = self.rig.hidden_groups.iter().position(|x| *x == g) { self.rig.hidden_groups.remove(i); } else { self.rig.hidden_groups.push(g); }
            }
            "bone_front" => self.rig.in_front = !self.rig.in_front,
            "deform_toggle" => self.rig.off = !self.rig.off,
            "free_toggle" => { let d = &mut self.objects[self.active].deform; d.free = !d.free; }
            "set_save" => {
                let list = self.selected_bones();
                let label = format!("تحديد {}", self.rig.sets.len() + 1);
                self.rig.sets.push((label, list));
            }
            "set_pick" => {
                let Some(list) = self.rig.sets.get(arg(0, 0.0) as usize).map(|s| s.1.clone()) else { return false };
                for (i, b) in self.rig.bones.iter_mut().enumerate() { b.selected = list.contains(&i); }
                if let Some(&first) = list.first() { self.rig.active = first; }
            }
            "con_add" if n > 0 => {
                let kind = (arg(0, 0.0) as u8).min(rig::KINDS - 1);
                let curve = self.curve_object();
                let target = self.other_bone();
                let mut c = Constraint { kind, target, influence: 1.0, curve, ..Default::default() };
                match kind {
                    0 | 1 => c.chain = 2,
                    10 => { c.min = -0.5; c.max = 0.5; }
                    11 => { c.min = -1.0; c.max = 1.0; }
                    12 => { c.min = 0.5; c.max = 1.5; }
                    13 => { c.min = 0.0; c.max = 1.0; }
                    15 => c.max = 1.0,
                    16 => c.max = 1.0,
                    _ => {}
                }
                self.rig.bones[active].constraints.push(c);
            }
            "con_remove" if n > 0 => {
                let i = arg(0, 0.0) as usize;
                let list = &mut self.rig.bones[active].constraints;
                if i >= list.len() { return false; }
                list.remove(i);
            }
            "con_set" | "con_pole" | "con_target" if n > 0 => {
                let other = self.other_bone();
                let curve = self.curve_object();
                let Some(c) = self.rig.bones[active].constraints.get_mut(arg(0, 0.0) as usize) else { return false };
                let v = arg(2, 0.0);
                match name {
                    "con_pole" => c.pole = other,
                    "con_target" => { c.target = other; c.curve = curve; }
                    _ => match arg(1, 0.0) as u32 {
                        0 => c.influence = v.clamp(0.0, 1.0),
                        1 => c.chain = v.max(0.0) as u32,
                        2 => c.stretch = v > 0.5,
                        3 => c.pole_angle = v,
                        4 => c.min = v,
                        5 => c.max = v,
                        6 => c.axis = (v as u8).min(2),
                        _ => return false,
                    },
                }
                if name == "con_set" && arg(1, 0.0) as u32 == 0 && self.rig.auto_key {
                    let k = Target { kind: 0, id: active as u32, prop: 9 + arg(0, 0.0) as u8 };
                    self.key_targets(&[k]);
                }
            }
            "rig_template" => {
                const KINDS: [&str; 9] = ["human", "limb", "torso", "face", "fingers", "quadruped", "bird", "creature", "mechanical"];
                let kind = KINDS[(arg(0, 0.0) as usize).min(8)];
                let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
                for o in self.objects.iter().filter(|o| o.visible && o.mesh.curve.is_none()) {
                    let (a, b) = o.mesh.bounds();
                    for i in 0..3 { lo[i] = lo[i].min(a[i]); hi[i] = hi[i].max(b[i]); }
                }
                if lo[0] > hi[0] { (lo, hi) = ([-1.0; 3], [1.0; 3]); }
                for mut b in template(kind, lo, hi) {
                    b.parent = b.parent.map(|p| p + n);
                    if self.rig.bones.iter().any(|x| x.name == b.name) {
                        b.name = format!("{} {}", b.name, n);
                    }
                    self.rig.bones.push(b);
                }
                self.rig.active = n;
            }
            "rig_generate" => self.generate_rig(),
            _ => return false,
        }
        self.rig.pose.resize(self.rig.bones.len(), Pose::default());
        true
    }

    fn curve_object(&self) -> u32 {
        let o = &self.objects[self.active];
        if o.mesh.curve.is_some() {
            return o.id;
        }
        self.objects.iter().find(|o| o.mesh.curve.is_some()).map_or(0, |o| o.id)
    }

    /// يبني أدوات التحكم فوق الهيكل الأولي: أهداف IK وأقطاب ودحرجة القدم وهدف العين
    fn generate_rig(&mut self) {
        let find = |bones: &[Bone], name: &str| bones.iter().position(|b| b.name == name);
        let control = |bones: &mut Vec<Bone>, name: String, parent: Option<usize>, head: V3, tail: V3, shape: u8| {
            let mut b = bone(&name, parent, head, tail, false);
            b.kind = 1;
            b.shape = shape;
            b.group = "التحكم".into();
            bones.push(b);
            bones.len() - 1
        };
        let bones = &mut self.rig.bones;
        for n in ["يمين", "يسار"] {
            // الذراع: هدف اليد وقطب المرفق
            if let (Some(fore), Some(hand)) = (find(bones, &format!("الساعد {n}")), find(bones, &format!("الكف {n}"))) {
                if find(bones, &format!("تحكم اليد {n}")).is_none() {
                    let wrist = bones[hand].head;
                    let elbow = bones[fore].head;
                    let l = rig::length(&bones[fore]);
                    let target = control(bones, format!("تحكم اليد {n}"), None, wrist, add(wrist, [0.0, l * 0.4, 0.0]), 2);
                    let pole_at = add(elbow, [0.0, 0.0, -l * 1.5]);
                    let pole = control(bones, format!("قطب المرفق {n}"), None, pole_at, add(pole_at, [0.0, l * 0.25, 0.0]), 3);
                    bones[fore].constraints.push(Constraint { kind: 0, target: Some(target), pole: Some(pole), influence: 1.0, chain: 2, ..Default::default() });
                    bones[hand].connected = false;
                    bones[hand].constraints.push(Constraint { kind: 4, target: Some(target), influence: 0.0, ..Default::default() });
                }
            }
            // الرجل: هدف القدم ودحرجتها وقطب الركبة
            if let (Some(shin), Some(foot)) = (find(bones, &format!("الساق {n}")), find(bones, &format!("القدم {n}"))) {
                if find(bones, &format!("تحكم القدم {n}")).is_none() {
                    let ankle = bones[foot].head;
                    let knee = bones[shin].head;
                    let toe = bones[foot].tail;
                    let l = rig::length(&bones[shin]);
                    let main = control(bones, format!("تحكم القدم {n}"), None, ankle, add(ankle, [0.0, 0.0, -l * 0.5]), 2);
                    let roll = control(bones, format!("دحرجة القدم {n}"), Some(main), toe, add(toe, [0.0, l * 0.3, 0.0]), 1);
                    let goal = control(bones, format!("هدف الكاحل {n}"), Some(roll), ankle, add(ankle, [0.0, l * 0.15, 0.0]), 3);
                    bones[goal].kind = 2;
                    let pole_at = add(knee, [0.0, 0.0, l * 1.5]);
                    let pole = control(bones, format!("قطب الركبة {n}"), None, pole_at, add(pole_at, [0.0, l * 0.25, 0.0]), 3);
                    bones[shin].constraints.push(Constraint { kind: 0, target: Some(goal), pole: Some(pole), influence: 1.0, chain: 2, ..Default::default() });
                    bones[foot].connected = false;
                    bones[foot].constraints.push(Constraint { kind: 7, target: Some(roll), influence: 1.0, ..Default::default() });
                }
            }
        }
        // العينين
        let eyes: Vec<usize> = ["العين يمين", "العين يسار"].iter().filter_map(|n| find(bones, n)).collect();
        if eyes.len() == 2 && find(bones, "هدف العين").is_none() {
            let mid = lerp(bones[eyes[0]].tail, bones[eyes[1]].tail, 0.5);
            let far = add(mid, [0.0, 0.0, 0.6]);
            let target = control(bones, "هدف العين".into(), None, far, add(far, [0.0, 0.08, 0.0]), 1);
            for &e in &eyes {
                let at = add(far, [bones[e].head[0] - mid[0], 0.0, 0.0]);
                let each = control(bones, format!("هدف {}", bones[e].name), Some(target), at, add(at, [0.0, 0.04, 0.0]), 3);
                bones[e].constraints.push(Constraint { kind: 9, target: Some(each), influence: 1.0, ..Default::default() });
            }
        }
        self.rig.pose.resize(self.rig.bones.len(), Pose::default());
    }

    fn pose_command(&mut self, name: &str, a: &[f32]) -> bool {
        let arg = |i: usize, d: f32| a.get(i).copied().unwrap_or(d);
        self.rig.pose.resize(self.rig.bones.len(), Pose::default());
        let list = self.selected_bones();
        let n = self.rig.bones.len();
        match name {
            "pose_rotate" => {
                // المحور بالعالم يتحول لمحاور العظم حتى يدور مثل ما تشوفه
                let axis = [arg(0, 0.0), arg(1, 0.0), arg(2, 1.0)];
                let mats = self.bone_matrices(&self.rig.pose);
                for &i in &list {
                    let m = &mats[i];
                    let local = norm([dot(norm(m.x), axis), dot(norm(m.y), axis), dot(norm(m.z), axis)]);
                    let p = &mut self.rig.pose[i];
                    let spun = M::trs([0.0; 3], p.rot, [1.0; 3]).turned(M::trs([0.0; 3], p.rot, [1.0; 3]).dir(local), arg(3, 0.0));
                    let e = spun.euler();
                    // أقرب زاوية مكافئة حتى ما تقفز الحركة
                    for k in 0..3 {
                        p.rot[k] = e[k] + ((p.rot[k] - e[k]) / (2.0 * PI)).round() * 2.0 * PI;
                    }
                }
                self.auto_key(&list, 3..6);
            }
            "pose_move" => {
                let d = [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)];
                let mats = self.bone_matrices(&self.rig.pose);
                for &i in &list {
                    // نحول إزاحة العالم لفضاء الأب الخاص بالعظم
                    let m = &mats[i];
                    let own = M::trs([0.0; 3], self.rig.pose[i].rot, self.rig.pose[i].scale);
                    let frame = M { x: m.x, y: m.y, z: m.z, t: [0.0; 3] }.mul(&own.inverse());
                    let local = frame.inverse().dir(d);
                    self.rig.pose[i].loc = add(self.rig.pose[i].loc, local);
                }
                self.auto_key(&list, 0..3);
            }
            "pose_scale" => {
                let k = arg(0, 1.0).clamp(0.2, 5.0);
                for &i in &list {
                    self.rig.pose[i].scale = mul(self.rig.pose[i].scale, k);
                }
                self.auto_key(&list, 6..9);
            }
            "pose_clear" => { for &i in &list { self.rig.pose[i] = Pose::default(); } self.auto_key(&list, 0..9); }
            "pose_clear_all" => self.rig.pose = vec![Pose::default(); n],
            "pose_copy" => self.rig.clipboard = list.iter().map(|&i| (self.rig.bones[i].name.clone(), self.rig.pose[i])).collect(),
            "pose_paste" | "pose_paste_mirror" => {
                let flip = name == "pose_paste_mirror";
                let mut done = Vec::new();
                for (label, p) in self.rig.clipboard.clone() {
                    let label = if flip { mirror_name(&label).unwrap_or(label) } else { label };
                    if let Some(i) = self.rig.bones.iter().position(|b| b.name == label) {
                        self.rig.pose[i] = if flip { p.mirrored() } else { p };
                        done.push(i);
                    }
                }
                self.auto_key(&done, 0..9);
            }
            "pose_mirror" => {
                let old = self.rig.pose.clone();
                let mut done = Vec::new();
                for &i in &list {
                    let label = mirror_name(&self.rig.bones[i].name);
                    let j = label.and_then(|l| self.rig.bones.iter().position(|b| b.name == l)).unwrap_or(i);
                    self.rig.pose[j] = old[i].mirrored();
                    done.push(j);
                }
                self.auto_key(&done, 0..9);
            }
            "pose_save" => {
                let label = format!("وضعية {}", self.rig.library.len() + 1);
                self.rig.library.push((label, self.rig.pose.clone()));
            }
            "pose_apply" => {
                let Some(p) = self.rig.library.get(arg(0, 0.0) as usize).map(|x| x.1.clone()) else { return false };
                for (i, x) in p.into_iter().enumerate().take(n) { self.rig.pose[i] = x; }
                let all: Vec<usize> = (0..n).collect();
                self.auto_key(&all, 0..9);
            }
            "pose_delete" => {
                let i = arg(0, 0.0) as usize;
                if i >= self.rig.library.len() { return false; }
                self.rig.library.remove(i);
            }
            _ => return false,
        }
        true
    }

    fn anim_command(&mut self, name: &str, a: &[f32]) -> bool {
        let arg = |i: usize, d: f32| a.get(i).copied().unwrap_or(d);
        let t = self.stage.frame as f32;
        let channel = arg(0, 0.0) as usize;
        match name {
            "key" => {
                // 0 الكل، 1 موقع، 2 دوران، 3 تحجيم، 4 كل الشخصية
                let props = match arg(0, 0.0) as u32 { 1 => 0..3, 2 => 3..6, 3 => 6..9, _ => 0..9 };
                let bones = if arg(0, 0.0) as u32 == 4 { (0..self.rig.bones.len()).collect() } else { self.selected_bones() };
                if bones.is_empty() { return false; }
                let list: Vec<Target> = bones.iter().flat_map(|&b| props.clone().map(move |prop| Target { kind: 0, id: b as u32, prop })).collect();
                self.key_targets(&list);
            }
            "key_object" => {
                let o = &self.objects[self.active];
                let id = o.id;
                let mut list: Vec<Target> = (0..3).map(|prop| Target { kind: 1, id, prop }).collect();
                if o.deform.path != 0 { list.push(Target { kind: 1, id, prop: 3 }); }
                self.key_targets(&list);
            }
            "key_light" => {
                if self.stage.lights.is_empty() { return false; }
                let id = self.stage.light.min(self.stage.lights.len() - 1) as u32;
                let list: Vec<Target> = (0..7).map(|prop| Target { kind: 3, id, prop }).collect();
                self.key_targets(&list);
            }
            "key_delete" => { for c in &mut self.action_mut().channels { c.remove(t); } self.action_mut().channels.retain(|c| !c.keys.is_empty() || c.driver.source.is_some()); }
            "key_clear_all" => self.action_mut().channels.clear(),
            "auto_key" => self.rig.auto_key = !self.rig.auto_key,
            "action_new" => {
                let label = format!("حركة {}", self.rig.actions.len() + 1);
                self.rig.actions.push(Action::new(label));
                self.rig.action = self.rig.actions.len() - 1;
            }
            "action_copy" => {
                let mut c = self.action_mut().clone();
                c.name = format!("{} نسخة", c.name);
                self.rig.actions.push(c);
                self.rig.action = self.rig.actions.len() - 1;
            }
            "action_delete" => {
                if self.rig.actions.is_empty() { return false; }
                self.rig.actions.remove(self.rig.action.min(self.rig.actions.len() - 1));
                self.rig.action = self.rig.action.saturating_sub(1);
            }
            "action_pick" => { if channel >= self.rig.actions.len() { return false; } self.rig.action = channel; self.animate(t); }
            "anim_marker" => {
                let m = &mut self.action_mut().markers;
                if let Some(i) = m.iter().position(|&x| x == t) { m.remove(i); } else { m.push(t); m.sort_by(f32::total_cmp); }
            }
            "range_start" => { let end = self.stage.end as f32; let a = self.action_mut(); let e = if a.range.1 > t { a.range.1 } else { end }; a.range = (t, e); }
            "range_end" => { let a = self.action_mut(); let s = a.range.0.min(t); a.range = (s, t); }
            "range_clear" => self.action_mut().range = (0.0, 0.0),
            "interp" | "ease" | "slope" => {
                // كل المفاتيح على الإطار الحالي (أو منحني واحد إذا انعطى)
                let v = arg(0, 0.0);
                let only = a.get(1).map(|&x| x as usize);
                for (i, c) in self.action_mut().channels.iter_mut().enumerate() {
                    if only.is_some_and(|o| o != i) { continue; }
                    for k in c.keys.iter_mut().filter(|k| (k.t - t).abs() < 0.5) {
                        match name {
                            "interp" => k.interp = (v as u8).min(2),
                            "ease" => k.ease = (v as u8).min(3),
                            _ => k.slope = if v > 900.0 { None } else { Some(v) },
                        }
                    }
                }
            }
            "key_move" => {
                // منحني، زمن المفتاح، الزمن الجديد، القيمة الجديدة
                let (from, to, value) = (arg(1, 0.0), arg(2, 0.0).max(0.0).round(), a.get(3).copied());
                let Some(c) = self.action_mut().channels.get_mut(channel) else { return false };
                let Some(i) = c.keys.iter().position(|k| (k.t - from).abs() < 0.5) else { return false };
                let mut k = c.keys.remove(i);
                k.t = to;
                if let Some(v) = value { k.v = v; }
                c.keys.retain(|x| (x.t - to).abs() >= 0.5);
                let at = c.keys.partition_point(|x| x.t < to);
                c.keys.insert(at, k);
                self.animate(t);
            }
            "curve_flags" => {
                let v = arg(2, 0.0);
                let Some(c) = self.action_mut().channels.get_mut(channel) else { return false };
                match arg(1, 0.0) as u32 {
                    0 => c.cycle = v > 0.5,
                    1 => c.noise = v.max(0.0),
                    2 => c.noise_speed = v.max(0.01),
                    3 => c.step = v.max(0.0),
                    4 => c.extrapolate = v > 0.5,
                    _ => return false,
                }
                self.animate(t);
            }
            "curve_delete" => {
                let list = &mut self.action_mut().channels;
                if channel >= list.len() { return false; }
                list.remove(channel);
            }
            "driver" => {
                // المنحني، منحني المصدر (-1 = فك)، المعامل، الإزاحة، الموجة
                let source = arg(1, -1.0);
                let list = &mut self.action_mut().channels;
                let from = (source >= 0.0).then(|| list.get(source as usize).map(|c| c.target)).flatten();
                let Some(c) = list.get_mut(channel) else { return false };
                if from == Some(c.target) { return false; }
                c.driver = Driver { source: from, factor: arg(2, 1.0), offset: arg(3, 0.0), wave: arg(4, 0.0) as u8 };
                self.animate(t);
            }
            "sample" => { let end = self.stage.end as f32; self.action_mut().sample(0.0, end, arg(0, 4.0)); }
            "retime" => { self.action_mut().retime(arg(0, 1.0)); self.animate(t); }
            "remap_add" => {
                // الإطار الحالي يعرض زمن الحركة المعطى
                let value = arg(0, t);
                let r = &mut self.action_mut().remap;
                r.retain(|x| x.0 != t);
                r.push((t, value));
                r.sort_by(|a, b| a.0.total_cmp(&b.0));
                self.animate(t);
            }
            "remap_clear" => self.action_mut().remap.clear(),
            "bake" => {
                // نحول نتيجة القيود لمفاتيح على العظام ونطفي القيود
                let end = self.stage.end;
                let n = self.rig.bones.len();
                let rests: Vec<M> = self.rig.bones.iter().map(rig::rest).collect();
                let keep = self.rig.pose.clone();
                let mut frames = Vec::with_capacity(end as usize + 1);
                for f in 0..=end {
                    self.animate(f as f32);
                    let mats = self.bone_matrices(&self.rig.pose);
                    let locals: Vec<Pose> = (0..n).map(|i| {
                        let base = match self.rig.bones[i].parent {
                            Some(p) => mats[p].mul(&rests[p].inverse()).mul(&rests[i]),
                            None => rests[i],
                        };
                        let m = base.inverse().mul(&mats[i]);
                        Pose { loc: m.t, rot: m.euler(), scale: m.scale_of() }
                    }).collect();
                    frames.push(locals);
                }
                self.rig.pose = keep;
                for b in &mut self.rig.bones {
                    b.constraints.clear();
                }
                let act = self.action_mut();
                act.channels.retain(|c| c.target.kind != 0);
                for i in 0..n {
                    for prop in 0..9 {
                        let c = act.channel(Target { kind: 0, id: i as u32, prop });
                        for (f, p) in frames.iter().enumerate() {
                            c.set(f as f32, p[i].get(prop));
                        }
                    }
                }
                self.animate(t);
            }
            "motion_path" => self.rig.motion_path = !self.rig.motion_path,
            _ => return false,
        }
        true
    }

    fn shape_command(&mut self, name: &str, a: &[f32]) -> bool {
        let arg = |i: usize, d: f32| a.get(i).copied().unwrap_or(d);
        let i = arg(0, 0.0) as usize;
        if name == "obj_path" {
            let curve = self.curve_object();
            let o = &mut self.objects[self.active];
            o.deform.path = if arg(0, 1.0) > 0.5 && curve != o.id { curve } else { 0 };
            return true;
        }
        if name == "obj_path_t" {
            let o = &mut self.objects[self.active];
            o.deform.path_t = arg(0, 0.0).clamp(0.0, 1.0);
            return true;
        }
        if name == "obj_offset" {
            let o = &mut self.objects[self.active];
            o.deform.offset = add(o.deform.offset, [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)]);
            return true;
        }
        match name {
            "shape_edit" | "shape_new" => {
                let o = &mut self.objects[self.active];
                if o.deform.editing != 0 { return false; }
                if name == "shape_new" {
                    let label = format!("شكل {}", o.deform.shapes.len() + 1);
                    o.deform.shapes.push(Shape { name: label, pos: o.mesh.pos.clone(), value: 0.0, mode: 0 });
                }
                let k = if name == "shape_new" { o.deform.shapes.len() - 1 } else { i };
                let Some(s) = o.deform.shapes.get(k).filter(|s| s.pos.len() == o.mesh.pos.len()) else { return false };
                let target = s.pos.clone();
                o.deform.base = std::mem::replace(&mut o.mesh.pos, target);
                o.deform.editing = k + 1;
                o.mesh.rebuild();
                o.version += 1;
                self.show_rest = true;
            }
            "shape_done" => {
                let o = &mut self.objects[self.active];
                let d = &mut o.deform;
                if d.editing == 0 || d.base.len() != o.mesh.pos.len() { d.editing = 0; return false; }
                if let Some(s) = d.shapes.get_mut(d.editing - 1) {
                    s.pos = o.mesh.pos.clone();
                }
                o.mesh.pos = std::mem::take(&mut d.base);
                d.editing = 0;
                o.mesh.rebuild();
                o.version += 1;
                self.show_rest = false;
            }
            "shape_value" => {
                let o = &mut self.objects[self.active];
                let id = o.id;
                let Some(s) = o.deform.shapes.get_mut(i) else { return false };
                s.value = arg(1, 0.0).clamp(-1.0, 2.0);
                if self.rig.auto_key { self.key_targets(&[Target { kind: 2, id, prop: i as u8 }]); }
            }
            "shape_key" => {
                let o = &self.objects[self.active];
                let id = o.id;
                if i >= o.deform.shapes.len() { return false; }
                self.key_targets(&[Target { kind: 2, id, prop: i as u8 }]);
            }
            "shape_delete" => {
                let o = &mut self.objects[self.active];
                if i >= o.deform.shapes.len() || o.deform.editing != 0 { return false; }
                o.deform.shapes.remove(i);
                let id = o.id;
                for act in &mut self.rig.actions {
                    act.channels.retain(|c| !(c.target.kind == 2 && c.target.id == id && c.target.prop as usize == i));
                    for c in act.channels.iter_mut().filter(|c| c.target.kind == 2 && c.target.id == id && c.target.prop as usize > i) {
                        c.target.prop -= 1;
                    }
                }
            }
            _ => return false,
        }
        true
    }

    /// أوامر الهيكل والتحريك. None = مو من هذي الأوامر
    pub fn rig_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let head = name.split('_').next().unwrap_or("");
        Some(match head {
            "bone" | "con" | "rig" | "set" | "deform" | "free" => self.bone_command(name, a),
            "pose" if name != "pose" => self.pose_command(name, a),
            "weight" | "group" => self.weights_command(name, a),
            "key" | "auto" | "action" | "anim" | "range" | "interp" | "ease" | "slope" | "driver" | "sample" | "retime" | "remap" | "bake" | "motion" => self.anim_command(name, a),
            "shape" | "obj" if matches!(name, "shape_new" | "shape_edit" | "shape_done" | "shape_value" | "shape_key" | "shape_delete" | "obj_path" | "obj_path_t" | "obj_offset") => self.shape_command(name, a),
            "phys" | "field" | "joint" => self.physics_command(name, a),
            _ if name == "curve_flags" || name == "curve_delete" => self.anim_command(name, a),
            _ => return None,
        })
    }

    /// العظام للرسم: [عدد، لكل عظم: رأس3 ذيل3 محور_x3 محدد نوع شكل مخفي نشط، عدد نقاط المسار، النقاط]
    pub fn bone_lines(&self) -> Vec<f32> {
        let bones = &self.rig.bones;
        let mats = if self.show_rest { bones.iter().map(rig::rest).collect() } else { self.bone_matrices(&self.rig.pose) };
        let mut out = vec![bones.len() as f32, self.rig.in_front as u8 as f32];
        for (i, b) in bones.iter().enumerate() {
            let l = rig::length(b);
            out.extend(mats[i].t);
            out.extend(mats[i].point([0.0, l, 0.0]));
            out.extend(mul(norm(mats[i].x), l));
            out.extend([b.selected as u8 as f32, b.kind as f32, b.shape as f32,
                (b.hidden || (!b.group.is_empty() && self.rig.hidden_groups.contains(&b.group))) as u8 as f32,
                (i == self.rig.active) as u8 as f32]);
        }
        let mut path = Vec::new();
        if self.rig.motion_path && self.rig.active < bones.len() {
            if let Some(action) = self.rig.actions.get(self.rig.action) {
                let l = rig::length(&bones[self.rig.active]);
                let step = (self.stage.end as f32 / 120.0).max(1.0);
                let mut f = 0.0;
                while f <= self.stage.end as f32 {
                    let mut pose = self.rig.pose.clone();
                    pose.resize(bones.len(), Pose::default());
                    for (i, p) in pose.iter_mut().enumerate() {
                        for prop in 0..9 {
                            if let Some(v) = action.value(Target { kind: 0, id: i as u32, prop }, f, 0) {
                                p.set(prop, v);
                            }
                        }
                    }
                    path.push(self.bone_matrices(&pose)[self.rig.active].point([0.0, l, 0.0]));
                    f += step;
                }
            }
        }
        out.push(path.len() as f32);
        out.extend(path.into_iter().flatten());
        out
    }

    fn label(&self, k: Target) -> String {
        const PROP: [&str; 9] = ["موقع X", "موقع Y", "موقع Z", "دوران X", "دوران Y", "دوران Z", "حجم X", "حجم Y", "حجم Z"];
        let object = || self.objects.iter().find(|o| o.id == k.id);
        match k.kind {
            0 => format!("{} • {}", self.rig.bones.get(k.id as usize).map_or("؟", |b| &b.name), PROP.get(k.prop as usize).copied().unwrap_or("تأثير القيد")),
            1 => format!("{} • {}", object().map_or("؟", |o| &o.name), ["موقع X", "موقع Y", "موقع Z", "المسار"][(k.prop as usize).min(3)]),
            2 => format!("{} • {}", object().map_or("؟", |o| &o.name), object().and_then(|o| o.deform.shapes.get(k.prop as usize)).map_or("؟", |s| &s.name)),
            _ => format!("ضوء {} • {}", k.id + 1, ["موقع X", "موقع Y", "موقع Z", "القوة", "أحمر", "أخضر", "أزرق"][(k.prop as usize).min(6)]),
        }
    }

    /// حالة الهيكل والتحريك للواجهة
    pub fn rig_info(&self) -> String {
        let r = &self.rig;
        let d = &self.objects[self.active].deform;
        let action = r.actions.get(r.action);
        let active = r.bones.get(r.active);
        json!({
            "physics": self.physics_info(),
            "bones": r.bones.iter().map(|b| &b.name).collect::<Vec<_>>(),
            "active": r.active,
            "selected": r.bones.iter().filter(|b| b.selected).count(),
            "bone": active.map(|b| json!({
                "name": b.name, "kind": b.kind, "roll": b.roll, "segments": b.segments, "easeIn": b.ease_in, "easeOut": b.ease_out,
                "envelope": b.envelope, "radius": b.radius, "shape": b.shape, "connected": b.connected, "hidden": b.hidden, "group": b.group,
                "parent": b.parent.map(|p| r.bones[p].name.clone()),
                "constraints": b.constraints.iter().map(|c| json!({
                    "kind": c.kind, "influence": c.influence, "chain": c.chain, "stretch": c.stretch, "poleAngle": c.pole_angle,
                    "min": c.min, "max": c.max, "axis": c.axis,
                    "target": c.target.and_then(|t| r.bones.get(t)).map(|b| b.name.clone()),
                    "pole": c.pole.and_then(|t| r.bones.get(t)).map(|b| b.name.clone()),
                })).collect::<Vec<_>>(),
            })),
            "autoKey": r.auto_key, "front": r.in_front, "path": r.motion_path, "off": r.off, "rest": self.show_rest,
            "library": r.library.iter().map(|x| &x.0).collect::<Vec<_>>(),
            "sets": r.sets.iter().map(|x| &x.0).collect::<Vec<_>>(),
            "hiddenGroups": r.hidden_groups,
            "groups": d.groups.iter().map(|g| json!({"name": g.name, "locked": g.locked})).collect::<Vec<_>>(),
            "group": d.group, "free": d.free, "onPath": d.path != 0, "pathT": d.path_t,
            "shapes": d.shapes.iter().map(|s| json!({"name": s.name, "value": s.value})).collect::<Vec<_>>(),
            "editing": d.editing,
            "actions": r.actions.iter().map(|a| &a.name).collect::<Vec<_>>(),
            "action": r.action,
            "markers": action.map(|a| a.markers.clone()).unwrap_or_default(),
            "range": action.map_or([0.0, 0.0], |a| [a.range.0, a.range.1]),
            "remap": action.map_or(0, |a| a.remap.len()),
            "channels": action.map(|a| a.channels.iter().map(|c| json!({
                "label": self.label(c.target),
                "bone": if c.target.kind == 0 { c.target.id as i64 } else { -1 },
                "keys": c.keys.iter().map(|k| json!([k.t, k.v, k.interp, k.ease])).collect::<Vec<_>>(),
                "cycle": c.cycle, "noise": c.noise, "noiseSpeed": c.noise_speed, "step": c.step, "extrapolate": c.extrapolate,
                "driven": c.driver.source.is_some(),
                "curve": if c.keys.len() > 1 {
                    let (a0, a1) = (c.keys[0].t, c.keys[c.keys.len() - 1].t);
                    (0..=80).filter_map(|i| c.eval(a0 + (a1 - a0) * i as f32 / 80.0)).collect::<Vec<f32>>()
                } else { Vec::new() },
            })).collect::<Vec<_>>()).unwrap_or_default(),
        }).to_string()
    }
}

// ───── الفيزياء ─────
impl Scene {
    /// مواقع المجسم المحركة بالإطار (بدون كاش الفيزياء)
    fn animated(&mut self, f: u32) -> Vec<Vec<V3>> {
        self.stage.frame = f;
        self.animate(f as f32);
        self.update_pose();
        self.objects.iter().map(|o| o.posed.as_ref().map_or_else(|| o.mesh.pos.clone(), |p| p.0.clone())).collect()
    }

    /// حجم نتيجة المحاكاة المتوقع
    pub fn cache_bytes(&self) -> usize {
        let verts: usize = self.objects.iter().filter(|o| !matches!(o.deform.physics.kind, 0 | physics::PASSIVE)).map(|o| o.mesh.pos.len()).sum();
        verts * (self.stage.end as usize + 1) * 12
    }

    /// يحسب المحاكاة لكل الإطارات ويخزنها
    pub fn bake_physics(&mut self) -> bool {
        use physics::*;
        let end = self.stage.end;
        for o in &mut self.objects {
            o.cache.clear();
        }
        if self.objects.iter().all(|o| o.deform.physics.kind == 0 || o.deform.physics.kind == PASSIVE) {
            return false;
        }
        // الرام 4 گيگا: ما نخزن نتيجة أكبر من الحد
        if self.cache_bytes() > CACHE_LIMIT {
            return false;
        }
        let show = std::mem::replace(&mut self.show_rest, false);
        let now = self.stage.frame;
        // الحركة أولاً لكل الإطارات
        let frames: Vec<Vec<Vec<V3>>> = (0..=end).map(|f| self.animated(f)).collect();
        let w = self.world.clone();
        let n = self.objects.len();
        let mut caches: Vec<Vec<Vec<V3>>> = vec![Vec::new(); n];
        let kind: Vec<u8> = self.objects.iter().map(|o| o.deform.physics.kind).collect();
        let meshes: Vec<&Mesh> = self.objects.iter().map(|o| &o.mesh).collect();

        let mut rigid: Vec<(u32, Rigid)> = Vec::new();
        let mut rigid_at = Vec::new();
        let mut soft: Vec<(usize, Soft)> = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            match kind[i] {
                RIGID => {
                    rigid.push((o.id, Rigid::new(&frames[0][i], &o.deform.physics)));
                    rigid_at.push(i);
                }
                SOFT | CLOTH => soft.push((i, Soft::new(&o.mesh, &frames[0][i], &o.deform.physics))),
                _ => {}
            }
        }
        let rigid_meshes: Vec<&Mesh> = rigid_at.iter().map(|&i| meshes[i]).collect();
        let quality = self.objects.iter().filter(|o| o.deform.physics.kind != 0).map(|o| o.deform.physics.quality).max().unwrap_or(10).clamp(2, 40);
        let mut anchors = std::collections::HashMap::new();
        for f in 0..=end as usize {
            if f > 0 {
                for s in 0..quality {
                    let u = (s + 1) as f32 / quality as f32;
                    let h = 1.0 / 24.0 / quality as f32;
                    let t = (f as f32 - 1.0 + u) / 24.0;
                    let blend = |i: usize| -> Vec<V3> { frames[f - 1][i].iter().zip(&frames[f][i]).map(|(a, b)| lerp(*a, *b, u)).collect() };
                    let still: Vec<(usize, Vec<V3>)> = (0..n).filter(|&i| kind[i] == PASSIVE || (kind[i] == 0 && self.objects[i].deform.physics.collide)).map(|i| (i, blend(i))).collect();
                    let walls: Vec<(Shape, f32, f32)> = still.iter().map(|(i, p)| {
                        let x = &self.objects[*i].deform.physics;
                        (Shape::new(x.shape, p, meshes[*i]), x.friction, x.bounce)
                    }).collect();
                    step_rigid(&mut rigid, &walls, &rigid_meshes, &mut anchors, &w, t, h);
                    if !soft.is_empty() {
                        let moving: Vec<(usize, Vec<V3>)> = rigid.iter().zip(&rigid_at).map(|((_, b), &i)| (i, b.positions())).collect();
                        let mut all: Vec<(Shape, f32, f32)> = walls;
                        all.extend(moving.iter().map(|(i, p)| {
                            let x = &self.objects[*i].deform.physics;
                            (Shape::new(x.shape, p, meshes[*i]), x.friction, x.bounce)
                        }));
                        for (i, body) in &mut soft {
                            let target = blend(*i);
                            body.step(&target, &all, &w, t, h);
                        }
                    }
                }
            }
            for ((_, b), &i) in rigid.iter().zip(&rigid_at) {
                caches[i].push(b.positions());
            }
            for (i, b) in &soft {
                caches[*i].push(b.x.clone());
            }
        }
        for i in 0..n {
            let set = self.objects[i].deform.physics.clone();
            if kind[i] != PARTICLES && kind[i] != HAIR {
                continue;
            }
            let Some(src) = self.objects.iter().position(|o| o.id == set.source) else { continue };
            // المصدر يمكن يكون هو متحرك بالفيزياء
            let at = |f: u32| -> Vec<V3> { caches[src].get(f as usize).unwrap_or(&frames[f as usize][src]).clone() };
            caches[i] = if kind[i] == PARTICLES {
                particles(&set, &w, end, &|f| {
                    let pos = at(f);
                    let mut nor = vec![[0.0f32; 3]; pos.len()];
                    for t in &meshes[src].tris {
                        let [a, b, c] = t.map(|v| pos[v as usize]);
                        let face = cross(sub(b, a), sub(c, a));
                        for &v in t {
                            nor[v as usize] = add(nor[v as usize], face);
                        }
                    }
                    (pos, nor.into_iter().map(norm).collect())
                })
            } else {
                hair(meshes[src], &set, &w, end, &at)
            };
        }
        for (i, c) in caches.into_iter().enumerate() {
            if c.first().is_some_and(|x| x.len() == self.objects[i].mesh.pos.len()) {
                self.objects[i].cache = c;
            }
        }
        self.show_rest = show;
        self.stage.frame = now;
        self.animate(now as f32);
        self.update_pose();
        true
    }

    fn physics_command(&mut self, name: &str, a: &[f32]) -> bool {
        use physics::*;
        let arg = |i: usize, d: f32| a.get(i).copied().unwrap_or(d);
        match name {
            "phys_type" => {
                let o = &mut self.objects[self.active];
                let k = (arg(0, 0.0) as u8).min(CLOTH);
                if matches!(o.deform.physics.kind, PARTICLES | HAIR) { return false; }
                o.deform.physics.kind = k;
                o.deform.physics.collide = k == PASSIVE || o.deform.physics.collide;
                o.cache.clear();
            }
            "phys_set" => {
                let o = &mut self.objects[self.active];
                let s = &mut o.deform.physics;
                let v = arg(1, 0.0);
                match arg(0, 0.0) as u32 {
                    0 => s.mass = v.clamp(0.01, 100.0),
                    1 => s.friction = v.clamp(0.0, 1.0),
                    2 => s.bounce = v.clamp(0.0, 1.0),
                    3 => s.shape = (v as u8).min(3),
                    4 => s.tension = v.clamp(0.0, 1.0),
                    5 => s.compression = v.clamp(0.0, 1.0),
                    6 => s.shear = v.clamp(0.0, 1.0),
                    7 => s.bending = v.clamp(0.0, 1.0),
                    8 => s.goal = v.clamp(0.0, 1.0),
                    9 => s.air = v.clamp(0.0, 5.0),
                    10 => s.quality = (v as u32).clamp(2, 40),
                    11 => s.self_collision = v > 0.5,
                    12 => s.sewing = v.clamp(0.0, 1.0),
                    13 => s.collide = v > 0.5,
                    14 => s.count = (v as u32).clamp(1, 2000),
                    15 => s.lifetime = v.clamp(1.0, 480.0),
                    16 => s.speed = v.clamp(0.0, 20.0),
                    17 => s.random = v.clamp(0.0, 2.0),
                    18 => s.size = v.clamp(0.002, 0.5),
                    19 => s.spin = v.clamp(0.0, 30.0),
                    20 => s.from = v.clamp(0.0, 480.0),
                    21 => s.to = v.clamp(0.0, 480.0),
                    22 => s.length = v.clamp(0.02, 3.0),
                    23 => s.segments = (v as u32).clamp(2, 12),
                    24 => s.clump = v.clamp(0.0, 1.0),
                    _ => return false,
                }
                // عدد الخصل والمقاطع يغير الشبكة نفسها
                let (kind, field) = (s.kind, arg(0, 0.0) as u32);
                let set = s.clone();
                if matches!(field, 14 | 18 | 22 | 23) && matches!(kind, PARTICLES | HAIR) {
                    let mesh = if kind == PARTICLES { Some(particle_mesh(set.count as usize)) }
                        else { self.objects.iter().find(|x| x.id == set.source).map(|src| hair_mesh(&src.mesh, &set)) };
                    if let Some(mesh) = mesh {
                        let o = &mut self.objects[self.active];
                        o.mesh = mesh;
                        o.version += 1;
                        o.cache.clear();
                    }
                }
            }
            "phys_particles" | "phys_hair" => {
                let src = &self.objects[self.active];
                if src.mesh.tris.is_empty() || matches!(src.deform.physics.kind, PARTICLES | HAIR) { return false; }
                let hairy = name == "phys_hair";
                let mut set = Settings { kind: if hairy { HAIR } else { PARTICLES }, source: src.id, ..Default::default() };
                if hairy { set.count = 300; set.size = 0.03; }
                set.to = self.stage.end as f32 * 0.66;
                let mesh = if hairy { hair_mesh(&src.mesh, &set) } else { particle_mesh(set.count as usize) };
                self.add(if hairy { "شعر" } else { "جسيمات" }, mesh);
                self.object().deform.physics = set;
            }
            "phys_bake" => return self.bake_physics(),
            "phys_free" => for o in &mut self.objects { o.cache.clear(); },
            "phys_world" => {
                let v = arg(1, 0.0);
                match arg(0, 0.0) as u32 {
                    0 => self.world.gravity = v.clamp(-20.0, 20.0),
                    1 => self.world.floor = v.clamp(-10.0, 10.0),
                    2 => self.world.floor_on = v > 0.5,
                    _ => return false,
                }
            }
            "field_add" => {
                if self.world.fields.len() >= 8 { return false; }
                let kind = (arg(0, 0.0) as u8).min(3);
                let (dir, strength) = match kind { 2 => ([0.0, 1.0, 0.0], 4.0), _ => ([1.0, 0.0, 0.0], 3.0) };
                self.world.fields.push(Field { kind, pos: [0.0; 3], dir, strength });
            }
            "field_remove" => {
                let i = arg(0, 0.0) as usize;
                if i >= self.world.fields.len() { return false; }
                self.world.fields.remove(i);
            }
            "field_set" => {
                let Some(f) = self.world.fields.get_mut(arg(0, 0.0) as usize) else { return false };
                let v = arg(2, 0.0);
                match arg(1, 0.0) as u32 {
                    0 => f.strength = v.clamp(-30.0, 30.0),
                    1 => f.dir = [v.cos(), 0.0, v.sin()],
                    2..=4 => f.pos[arg(1, 2.0) as usize - 2] = v,
                    _ => return false,
                }
            }
            "joint_add" => {
                let id = self.objects[self.active].id;
                let other = arg(1, 0.0) as u32;
                if other == id || self.objects[self.active].deform.physics.kind != RIGID { return false; }
                self.world.joints.push(Joint { kind: (arg(0, 0.0) as u8).min(1), a: id, b: other, axis: 2, stiffness: 0.5 });
            }
            "joint_set" => {
                let Some(j) = self.world.joints.get_mut(arg(0, 0.0) as usize) else { return false };
                match arg(1, 0.0) as u32 {
                    0 => j.axis = (arg(2, 0.0) as u8).min(2),
                    1 => j.stiffness = arg(2, 0.5).clamp(0.0, 3.0),
                    _ => return false,
                }
            }
            "joint_remove" => {
                let i = arg(0, 0.0) as usize;
                if i >= self.world.joints.len() { return false; }
                self.world.joints.remove(i);
            }
            _ => return false,
        }
        true
    }

    pub fn physics_info(&self) -> serde_json::Value {
        let o = &self.objects[self.active];
        let s = serde_json::to_value(&o.deform.physics).unwrap_or_default();
        let name = |id: u32| self.objects.iter().find(|o| o.id == id).map_or("العالم".to_string(), |o| o.name.clone());
        json!({
            "tooBig": self.cache_bytes() > CACHE_LIMIT, "set": s, "baked": self.objects.iter().any(|o| !o.cache.is_empty()),
            "gravity": self.world.gravity, "floor": self.world.floor, "floorOn": self.world.floor_on,
            "fields": self.world.fields.iter().map(|f| json!({"kind": f.kind, "strength": f.strength, "angle": f.dir[2].atan2(f.dir[0]), "pos": f.pos})).collect::<Vec<_>>(),
            "joints": self.world.joints.iter().map(|j| json!({"kind": j.kind, "a": name(j.a), "b": name(j.b), "axis": j.axis, "stiffness": j.stiffness})).collect::<Vec<_>>(),
            "others": self.objects.iter().filter(|x| x.id != o.id && x.deform.physics.kind == physics::RIGID).map(|x| json!({"id": x.id, "name": x.name})).collect::<Vec<_>>(),
        })
    }
}

/// العضلات: انتفاخ وانزلاق الجلد حسب انثناء المفصل
fn bulge(bones: &[Bone], skin: &Skin, muscles: &[crate::motion::Muscle], rest: &[V3], nor: &[V3], pos: &mut [V3]) {
    for m in muscles {
        let Some(i) = bones.iter().position(|b| b.name == m.bone) else { continue };
        let Some(p) = bones[i].parent else { continue };
        let (a, b) = (norm(sub(bones[p].tail, bones[p].head)), norm(sub(bones[i].tail, bones[i].head)));
        let dir = |k: usize, v: V3| norm(skin.mats[k].dir(v));
        let angle = |x: V3, y: V3| dot(x, y).clamp(-1.0, 1.0).acos();
        let factor = ((angle(dir(p, a), dir(i, b)) - angle(a, b)) / (PI * 0.66)).clamp(-0.35, 1.0);
        if factor.abs() < 1e-3 {
            continue;
        }
        let along = dir(p, a);
        for v in 0..pos.len() {
            let q = 1.0 - dist(rest[v], m.center) / m.radius;
            if q > 0.0 {
                let k = q * q * (3.0 - 2.0 * q) * factor;
                pos[v] = add(pos[v], add(mul(dir(p, nor[v]), m.amount * k), mul(along, -m.slide * k)));
            }
        }
    }
}
