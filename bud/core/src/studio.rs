//! أدوات الإنتاج: لقطات ومعلومات المشروع، سكربتات، نص مجسم، ملصقات، تعبئة شبكية، قص،
//! تظليل مسطح، إرخاء UV، مجموعات UV، أشكال تصحيحية، ظلال الحركة ومساراتها، مستويات التفاصيل.
use crate::curve::{Curve, Point};
use crate::math::*;
use crate::mesh::Mesh;
use crate::ops;
use crate::scene::Scene;
use crate::tools;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Meta {
    pub title: String,
    pub author: String,
    pub note: String,
    pub shots: Vec<Shot>,
    /// سلسلة عقد التركيب
    pub comp: Vec<(u8, f32)>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Shot {
    pub name: String,
    pub start: u32,
    pub end: u32,
    pub camera: usize,
    /// حالة المراجعة: 0 مسودة، 1 للمراجعة، 2 معتمدة
    pub status: u8,
}

/// شبكة من قناع نقطي (للنص العربي: أندرويد يرسمه وإحنا نجسمه). mask بعرض w، القيمة فوق 127 تعني داخل
pub fn relief(mask: &[u8], w: usize, h: usize, depth: f32) -> Mesh {
    let inside = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize] > 127;
    let cell = 3.0 / w.max(h).max(1) as f32;
    let mut pos: Vec<V3> = Vec::new();
    let mut tris = Vec::new();
    let mut ids: HashMap<(usize, usize, bool), u32> = HashMap::new();
    let mut vert = |pos: &mut Vec<V3>, x: usize, y: usize, front: bool| -> u32 {
        *ids.entry((x, y, front)).or_insert_with(|| {
            pos.push([(x as f32 - w as f32 / 2.0) * cell, (h as f32 / 2.0 - y as f32) * cell, if front { depth / 2.0 } else { -depth / 2.0 }]);
            pos.len() as u32 - 1
        })
    };
    for y in 0..h {
        for x in 0..w {
            if !inside(x as i64, y as i64) {
                continue;
            }
            // أعلى يسار، أعلى يمين، أسفل يمين، أسفل يسار
            let corner = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let f = corner.map(|(a, b)| vert(&mut pos, a, b, true));
            let b = corner.map(|(a, c)| vert(&mut pos, a, c, false));
            tris.extend([[f[0], f[3], f[2]], [f[0], f[2], f[1]], [b[0], b[2], b[3]], [b[0], b[1], b[2]]]);
            let sides = [(0, 1, 0i64, -1i64), (1, 2, 1, 0), (2, 3, 0, 1), (3, 0, -1, 0)];
            for (i, j, dx, dy) in sides {
                if !inside(x as i64 + dx, y as i64 + dy) {
                    tris.extend([[f[i], f[j], b[j]], [f[i], b[j], b[i]]]);
                }
            }
        }
    }
    Mesh::new(pos, tris)
}

/// يطبع صورة RGBA على المجسم بالاتجاه المعطى (ملصق على ألوان الرؤوس)
pub fn decal(m: &mut Mesh, rgba: &[u8], side: usize, center: V3, normal: V3, size: f32) -> usize {
    let n = norm(normal);
    let up = if n[1].abs() > 0.95 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] };
    let right = norm(cross(up, n));
    let top = cross(n, right);
    if m.paint.colors.len() != m.pos.len() {
        m.paint.colors = vec![[1.0; 3]; m.pos.len()];
    }
    let mut count = 0;
    for v in 0..m.pos.len() {
        let d = sub(m.pos[v], center);
        let (x, y) = (dot(d, right) / size + 0.5, 0.5 - dot(d, top) / size);
        if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) || dot(d, n).abs() > size * 0.5 || dot(m.nor[v], n) < 0.1 {
            continue;
        }
        let at = ((y * side as f32) as usize * side + (x * side as f32) as usize) * 4;
        let Some(px) = rgba.get(at..at + 4) else { continue };
        let a = px[3] as f32 / 255.0;
        if a > 0.01 {
            let c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0];
            m.paint.colors[v] = lerp(m.paint.colors[v], c, a);
            count += 1;
        }
    }
    count
}

/// يسد فتحة حلقتها من 4×n رأس برقعة شبكية
pub fn grid_fill(m: &mut Mesh) -> bool {
    let loops = tools::boundary_loops(m);
    let Some(ring) = loops.iter().find(|l| l.len() >= 8 && l.len() % 4 == 0) else { return false };
    let n = ring.len() / 4;
    let at = |k: usize| m.pos[ring[k % ring.len()] as usize];
    let corners = [at(0), at(n), at(2 * n), at(3 * n)];
    let mut grid = vec![0u32; (n + 1) * (n + 1)];
    let mut pos = m.pos.clone();
    let colored = m.paint.colors.len() == m.pos.len();
    let mut colors = m.paint.colors.clone();
    for j in 0..=n {
        for i in 0..=n {
            let edge = if j == 0 { Some(i) } else if i == n { Some(n + j) } else if j == n { Some(3 * n - i) } else if i == 0 { Some(4 * n - j) } else { None };
            grid[j * (n + 1) + i] = match edge {
                Some(k) => ring[k % ring.len()],
                None => {
                    let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                    let (bottom, top) = (at(i), at(3 * n - i));
                    let (left, right) = (at(4 * n - j), at(n + j));
                    let blend = lerp(lerp(corners[0], corners[1], u), lerp(corners[3], corners[2], u), v);
                    pos.push(sub(add(lerp(bottom, top, v), lerp(left, right, u)), blend));
                    if colored {
                        colors.push(colors[ring[i] as usize]);
                    }
                    pos.len() as u32 - 1
                }
            };
        }
    }
    // اتجاه الرقعة عكس اتجاه حافة الفتحة حتى تتسق
    let mut tris = m.tris.clone();
    let has = |a: u32, b: u32| m.tris.iter().any(|t| (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b));
    let forward = has(ring[0], ring[1]);
    let old = tris.len();
    for j in 0..n {
        for i in 0..n {
            let q = [grid[j * (n + 1) + i], grid[j * (n + 1) + i + 1], grid[(j + 1) * (n + 1) + i + 1], grid[(j + 1) * (n + 1) + i]];
            let q = if forward { [q[0], q[3], q[2], q[1]] } else { q };
            tris.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        }
    }
    let mut out = Mesh::new(pos, tris);
    out.paint = m.paint.clone();
    out.paint.colors = colors;
    for k in (old..out.tris.len()).step_by(2) {
        let t = out.tris[k];
        out.hidden.insert((t[0].min(t[2]), t[0].max(t[2])));
    }
    out.paint.fit(out.pos.len(), out.tris.len());
    *m = out;
    true
}

/// تظليل مسطح: كل وجه برؤوسه
pub fn split_faces(m: &mut Mesh) {
    let mut pos = Vec::with_capacity(m.tris.len() * 3);
    let mut colors = Vec::new();
    let mut tris = Vec::with_capacity(m.tris.len());
    for t in &m.tris {
        let base = pos.len() as u32;
        for &v in t {
            pos.push(m.pos[v as usize]);
            if !m.paint.colors.is_empty() {
                colors.push(m.paint.color(v as usize));
            }
        }
        tris.push([base, base + 1, base + 2]);
    }
    let mut out = Mesh::new(pos, tris);
    out.paint = m.paint.clone();
    out.paint.colors = colors;
    *m = out;
}

/// يرخي إحداثيات UV الداخلية (الحدود ثابتة)
pub fn relax_uv(m: &mut Mesh, rounds: usize) -> bool {
    if m.paint.uv.len() != m.tris.len() * 3 {
        return false;
    }
    let key = |v: u32, uv: [f32; 2]| (v, (uv[0] * 8192.0).round() as i32, (uv[1] * 8192.0).round() as i32);
    let mut ids = HashMap::new();
    let mut points: Vec<[f32; 2]> = Vec::new();
    let corner: Vec<usize> = m.tris.iter().flatten().zip(&m.paint.uv).map(|(&v, &uv)| *ids.entry(key(v, uv)).or_insert_with(|| {
        points.push(uv);
        points.len() - 1
    })).collect();
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    for t in corner.chunks_exact(3) {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut fixed = vec![false; points.len()];
    let mut near = vec![Vec::new(); points.len()];
    for (&(a, b), &n) in &edges {
        near[a].push(b);
        near[b].push(a);
        if n == 1 {
            fixed[a] = true;
            fixed[b] = true;
        }
    }
    for _ in 0..rounds.clamp(1, 100) {
        for i in 0..points.len() {
            if fixed[i] || near[i].is_empty() {
                continue;
            }
            let sum = near[i].iter().fold([0.0; 2], |s, &j| [s[0] + points[j][0], s[1] + points[j][1]]);
            let k = 1.0 / near[i].len() as f32;
            points[i] = [points[i][0] * 0.4 + sum[0] * k * 0.6, points[i][1] * 0.4 + sum[1] * k * 0.6];
        }
    }
    for (slot, &c) in m.paint.uv.iter_mut().zip(&corner) {
        *slot = points[c];
    }
    true
}

impl Scene {
    pub fn set_info(&mut self, title: &str, author: &str, note: &str) {
        let cut = |s: &str| s.chars().take(500).collect::<String>();
        (self.world.meta.title, self.world.meta.author, self.world.meta.note) = (cut(title), cut(author), cut(note));
    }

    /// سكربت «بُعد»: سطر لكل أمر «اسم رقم رقم…»، والسطر الي يبدي بـ # تعليق، و«كرر N ... انتهى»
    pub fn run_script(&mut self, text: &str) -> String {
        let lines: Vec<&str> = text.lines().take(2000).collect();
        let (mut done, mut failed) = (0, Vec::new());
        let mut i = 0;
        let mut loops: Vec<(usize, u32)> = Vec::new();
        let mut budget = 5000;
        while i < lines.len() && budget > 0 {
            budget -= 1;
            let mut words = lines[i].split_whitespace();
            let Some(name) = words.next() else {
                i += 1;
                continue;
            };
            if name.starts_with('#') {
            } else if name == "كرر" || name == "repeat" {
                let n = words.next().and_then(|w| w.parse().ok()).unwrap_or(1u32).clamp(1, 200);
                loops.push((i, n));
            } else if name == "انتهى" || name == "end" {
                if let Some((start, left)) = loops.pop() {
                    if left > 1 {
                        loops.push((start, left - 1));
                        i = start;
                    }
                }
            } else {
                let args: Vec<f32> = words.filter_map(|w| w.parse().ok()).filter(|v: &f32| v.is_finite()).collect();
                if self.command(name, &args) {
                    done += 1;
                } else if failed.len() < 8 {
                    failed.push(format!("سطر {}: {name}", i + 1));
                }
            }
            i += 1;
        }
        self.report = if failed.is_empty() { format!("انتفذ {done} أمر") } else { format!("انتفذ {done} • ما اشتغل: {}", failed.join("، ")) };
        self.report.clone()
    }

    /// نص مجسم من قناع رسمته الواجهة
    pub fn add_relief(&mut self, mask: &[u8], w: usize, h: usize, depth: f32) -> bool {
        if w == 0 || h == 0 || w > 1024 || h > 1024 || mask.len() < w * h {
            return false;
        }
        let mut m = relief(mask, w, h, depth.clamp(0.02, 2.0));
        if m.tris.is_empty() || m.tris.len() > 600_000 {
            return false;
        }
        for p in &mut m.pos {
            *p = add(*p, self.cursor);
        }
        m.rebuild();
        self.add("نص", m);
        true
    }

    /// ملصق على المجسم النشط عند الرأس المختار (أو من الأمام)
    pub fn add_decal(&mut self, rgba: &[u8], side: usize, size: f32) -> bool {
        if side == 0 || side > 2048 || rgba.len() < side * side * 4 {
            return false;
        }
        let m = &self.objects[self.active].mesh;
        let (lo, hi) = m.bounds();
        let (center, normal) = match self.picked.last().filter(|&&v| (v as usize) < m.pos.len()) {
            Some(&v) => (m.pos[v as usize], m.nor[v as usize]),
            None => ([(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, hi[2]], [0.0, 0.0, 1.0]),
        };
        let mut copy = m.clone();
        if decal(&mut copy, rgba, side, center, normal, size.clamp(0.05, 50.0)) == 0 {
            return false;
        }
        self.change("ملصق", |x| *x = copy);
        true
    }

    pub(crate) fn studio_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let frame = self.stage.frame;
        Some(match name {
            "shot_add" => {
                let shots = &mut self.world.meta.shots;
                if shots.len() >= 200 {
                    return Some(false);
                }
                let start = arg(0, frame as f32) as u32;
                let end = (arg(1, (start + 48) as f32) as u32).max(start + 1);
                shots.push(Shot { name: format!("لقطة {}", shots.len() + 1), start, end, camera: self.stage.camera, status: 0 });
                self.stage.markers.retain(|m| m.0 != start);
                self.stage.markers.push((start, self.stage.camera as u8));
                self.stage.end = self.stage.end.max(end);
                true
            }
            "shot_pick" => {
                let Some(s) = self.world.meta.shots.get(arg(0, 0.0) as usize) else { return Some(false) };
                (self.stage.frame, self.stage.camera) = (s.start, s.camera.min(self.stage.cameras.len() - 1));
                self.animate(self.stage.frame as f32);
                true
            }
            "shot_status" => {
                let Some(s) = self.world.meta.shots.get_mut(arg(0, 0.0) as usize) else { return Some(false) };
                s.status = (s.status + 1) % 3;
                true
            }
            "shot_delete" => {
                let i = arg(0, 0.0) as usize;
                if i >= self.world.meta.shots.len() {
                    return Some(false);
                }
                let s = self.world.meta.shots.remove(i);
                self.stage.markers.retain(|m| m.0 != s.start);
                true
            }
            "grid_fill" => {
                let mut m = self.objects[self.active].mesh.clone();
                if !grid_fill(&mut m) {
                    return Some(false);
                }
                self.change("تعبئة شبكية", |o| *o = m);
                true
            }
            "trim_masked" => {
                // نشيل الأوجه المقنعة كلها ونسد الفتحة
                let m = &self.objects[self.active].mesh;
                let faces: Vec<usize> = (0..m.tris.len()).filter(|&f| m.tris[f].iter().all(|&v| m.mask[v as usize] > 0.5)).collect();
                let mut copy = m.clone();
                if faces.is_empty() || faces.len() == m.tris.len() || !crate::extra::delete_faces(&mut copy, &faces) {
                    return Some(false);
                }
                if arg(0, 1.0) > 0.5 {
                    ops::fill_holes(&mut copy);
                }
                copy.mask.iter_mut().for_each(|v| *v = 0.0);
                self.change("قص", |o| *o = copy);
                self.selected.clear();
                self.picked.clear();
                true
            }
            "shade_flat" => {
                if self.objects[self.active].mesh.tris.len() > 200_000 {
                    return Some(false);
                }
                self.change("تظليل مسطح", split_faces);
                self.selected.clear();
                self.picked.clear();
                true
            }
            "shade_smooth" => {
                self.change("تظليل ناعم", |m| {
                    let (lo, hi) = m.bounds();
                    m.merge_by_distance(dist(lo, hi) * 1e-6);
                });
                true
            }
            "uv_relax" => {
                let mut m = self.objects[self.active].mesh.clone();
                if !relax_uv(&mut m, arg(0, 20.0) as usize) {
                    return Some(false);
                }
                self.change("إرخاء UV", |o| *o = m);
                true
            }
            "uv_keep" => {
                // يخزن فرد UV الحالي كمجموعة ثانية
                let o = self.object();
                if o.mesh.paint.uv.is_empty() || o.deform.uv_sets.len() >= 4 {
                    return Some(false);
                }
                o.deform.uv_sets.push(o.mesh.paint.uv.clone());
                true
            }
            "uv_swap" => {
                let o = self.object();
                let i = arg(0, 0.0) as usize;
                if o.deform.uv_sets.get(i).is_none_or(|s| s.len() != o.mesh.tris.len() * 3) {
                    return Some(false);
                }
                std::mem::swap(&mut o.deform.uv_sets[i], &mut o.mesh.paint.uv);
                o.version += 1;
                true
            }
            "align" => {
                // 0 للأرضية، 1 للمركز، 2 مركز X، 3 للمجسم المختار
                let kind = arg(0, 0.0) as u32;
                let floor = self.world.floor;
                let target = self.objects.get(arg(1, -1.0).max(-1.0) as usize).filter(|_| arg(1, -1.0) >= 0.0).map(|o| o.mesh.bounds());
                let (lo, hi) = self.objects[self.active].mesh.bounds();
                let c = mul(add(lo, hi), 0.5);
                let d = match kind {
                    0 => [0.0, floor - lo[1], 0.0],
                    1 => mul(c, -1.0),
                    2 => [-c[0], 0.0, 0.0],
                    _ => match target {
                        Some((a, b)) => sub(mul(add(a, b), 0.5), c),
                        None => return Some(false),
                    },
                };
                self.change("محاذاة", |m| crate::extra::transform(m, d, 0, 0.0, [1.0; 3]));
                true
            }
            "shape_drive" => {
                // الشكل يشتغل تلقائياً لما ينطوي العظم النشط: عند الزاوية المعطاة يصير كامل
                let shape = arg(0, 0.0) as usize;
                let Some(bone) = self.rig.bones.get(self.rig.active).map(|b| b.name.clone()) else { return Some(false) };
                let full = arg(1, 1.57);
                let o = self.object();
                if shape >= o.deform.shapes.len() || full.abs() < 0.05 {
                    return Some(false);
                }
                o.deform.drives.retain(|d| d.0 != shape);
                o.deform.drives.push((shape, bone, full));
                true
            }
            "shape_undrive" => {
                self.object().deform.drives.clear();
                true
            }
            "onion_add" => {
                // نسخ شفافة للوضعية قبل وبعد الإطار الحالي
                let step = (arg(0, 6.0) as i64).clamp(1, 120);
                let count = (arg(1, 2.0) as i64).clamp(1, 4);
                self.studio_command("onion_clear", &[]);
                let index = self.active;
                let mut ghosts = Vec::new();
                for k in (-count..=count).filter(|&k| k != 0) {
                    let f = (frame as i64 + k * step).clamp(0, self.stage.end as i64) as u32;
                    self.stage.frame = f;
                    self.animate(f as f32);
                    self.update_pose();
                    let o = &self.objects[index];
                    let pos = o.posed.as_ref().map_or_else(|| o.mesh.pos.clone(), |p| p.0.clone());
                    ghosts.push((k, pos, o.mesh.tris.clone()));
                }
                self.stage.frame = frame;
                self.animate(frame as f32);
                let id = self.objects[index].id;
                for (k, pos, tris) in ghosts {
                    let mut m = Mesh::new(pos, tris);
                    let color = if k < 0 { [1.0, 0.3, 0.25] } else { [0.3, 1.0, 0.45] };
                    let mut mat = crate::paint::Material { color, ..Default::default() };
                    mat.extra[12] = 0.28;
                    m.paint.materials = vec![mat];
                    self.add(GHOST, m);
                    self.object().deform.free = true;
                }
                self.active = self.objects.iter().position(|o| o.id == id).unwrap_or(0);
                true
            }
            "onion_clear" => {
                let id = self.objects[self.active].id;
                let before = self.objects.len();
                if self.objects.iter().any(|o| !o.name.starts_with(GHOST)) {
                    self.objects.retain(|o| !o.name.starts_with(GHOST));
                }
                self.active = self.objects.iter().position(|o| o.id == id).unwrap_or(0);
                self.objects.len() != before
            }
            "trail_add" => {
                // مسار طرف العظم النشط كأنبوب رفيع
                let Some(b) = self.rig.bones.get(self.rig.active) else { return Some(false) };
                let (bone, length) = (self.rig.active, crate::rig::length(b));
                let end = self.stage.end.min(960);
                let mut points: Vec<V3> = Vec::new();
                for f in 0..=end {
                    self.animate(f as f32);
                    let m = self.bone_matrices(&self.rig.pose)[bone].point([0.0, length, 0.0]);
                    if points.last().is_none_or(|&p| dist(p, m) > 0.02) {
                        points.push(m);
                    }
                }
                self.animate(frame as f32);
                if points.len() < 2 {
                    return Some(false);
                }
                let curve = Curve { bezier: false, bevel: 0.012, extrude: 0.0, cyclic: false, points: points.iter().map(|&co| Point { co, handle: [0.1, 0.0, 0.0], radius: 1.0, tilt: 0.0 }).collect() };
                let mut m = curve.mesh();
                m.curve = Some(Box::new(curve));
                m.paint.colors = vec![[1.0, 0.8, 0.1]; m.pos.len()];
                self.add("مسار حركة", m);
                self.object().deform.free = true;
                true
            }
            "lod_show" => {
                // 0 كامل، 1 نص، 2 ربع. الأصل محفوظ ويرجع
                let level = (arg(0, 0.0) as u32).min(2);
                let o = self.object();
                if o.deform.base_mesh.is_some() || !o.deform.groups.is_empty() {
                    return Some(false);
                }
                let full = o.deform.full.take().unwrap_or_else(|| Box::new(crate::sim::Base { pos: o.mesh.pos.clone(), tris: o.mesh.tris.clone(), colors: o.mesh.paint.colors.clone() }));
                let mut m = Mesh::new(full.pos.clone(), full.tris.clone());
                m.paint.colors.clone_from(&full.colors);
                m.paint.materials.clone_from(&o.mesh.paint.materials);
                if level > 0 {
                    crate::edit::decimate(&mut m, if level == 1 { 0.5 } else { 0.2 });
                    o.deform.full = Some(full);
                }
                o.mesh = m;
                o.version += 1;
                self.selected.clear();
                self.picked.clear();
                true
            }
            _ => return None,
        })
    }
}

pub const GHOST: &str = "ظل الحركة";
