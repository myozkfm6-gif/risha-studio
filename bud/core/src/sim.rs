//! محاكيات إضافية: سائل، دخان ونار وغيوم، تكسير، زحام، مركبة، تحويل الفيزياء لمفاتيح،
//! نسخ مرتبطة، ومكدس المعدلات (العقد المبسطة).
use crate::anim::{Action, Target};
use crate::armature::Group;
use crate::gen;
use crate::math::*;
use crate::mesh::Mesh;
use crate::ops;
use crate::physics::{particle_mesh, rand, Shape};
use crate::remesh;
use crate::rig::{self, Bone, Pose};
use crate::scene::Scene;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::TAU;

/// معدل بالمكدس: يتطبق بالترتيب على الشبكة الأصلية وتكدر تغيره بأي وقت
#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Node {
    /// 0 تقسيم، 1 ضوضاء، 2 مصفوفة، 3 مرآة، 4 برم، 5 ثني، 6 سماكة، 7 إعادة بناء، 8 موج متحرك
    pub kind: u8,
    pub amount: f32,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Base {
    pub pos: Vec<V3>,
    pub tris: Vec<[u32; 3]>,
    pub colors: Vec<V3>,
}

fn hash_key(p: V3, cell: f32) -> [i32; 3] {
    p.map(|x| (x / cell).floor() as i32)
}

/// سائل جسيمي (موضعي): جاذبية وضغط ولزوجة داخل حوض، ويصطدم بالمجسمات. يرجع مراكز الجسيمات لكل إطار
pub fn fluid(count: usize, frames: u32, box_half: f32, source: V3, radius: f32, colliders: &[Shape]) -> Vec<Vec<V3>> {
    let mut p: Vec<V3> = Vec::new();
    let mut prev: Vec<V3> = Vec::new();
    let mut out = Vec::with_capacity(frames as usize + 1);
    let per_frame = (count / (frames as usize / 2).max(1)).max(4);
    let d = radius * 1.8;
    let sub_steps = 4;
    let h = 1.0 / 24.0 / sub_steps as f32;
    let mut born = 0u32;
    for _ in 0..=frames {
        for _ in 0..per_frame {
            if p.len() >= count {
                break;
            }
            born += 1;
            let jitter = [rand(born * 3) - 0.5, rand(born * 3 + 1) - 0.5, rand(born * 3 + 2) - 0.5];
            let at = add(source, mul(jitter, d * 3.0));
            p.push(at);
            prev.push(at);
        }
        for _ in 0..sub_steps {
            for i in 0..p.len() {
                let v = mul(sub(p[i], prev[i]), 0.995);
                prev[i] = p[i];
                p[i] = add(p[i], add(v, [0.0, -9.8 * h * h, 0.0]));
            }
            for _ in 0..2 {
                let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
                for (i, &q) in p.iter().enumerate() {
                    grid.entry(hash_key(q, d)).or_default().push(i as u32);
                }
                for i in 0..p.len() {
                    let k = hash_key(p[i], d);
                    for x in -1..=1 {
                        for y in -1..=1 {
                            for z in -1..=1 {
                                for &j in grid.get(&[k[0] + x, k[1] + y, k[2] + z]).into_iter().flatten() {
                                    let j = j as usize;
                                    if j <= i {
                                        continue;
                                    }
                                    let delta = sub(p[i], p[j]);
                                    let dist = len(delta);
                                    if dist < d && dist > 1e-6 {
                                        let push = mul(delta, (d - dist) / dist * 0.4);
                                        p[i] = add(p[i], push);
                                        p[j] = sub(p[j], push);
                                    }
                                }
                            }
                        }
                    }
                }
                for q in p.iter_mut() {
                    for c in colliders {
                        if let Some((n, depth)) = c.contact(*q, radius) {
                            *q = add(*q, mul(n, depth));
                        }
                    }
                    q[0] = q[0].clamp(-box_half, box_half);
                    q[2] = q[2].clamp(-box_half, box_half);
                    q[1] = q[1].max(radius);
                }
            }
        }
        // الي ما انولد بعد نخفيه بالمصدر
        let mut frame = p.clone();
        frame.resize(count, source);
        out.push(frame);
    }
    out
}

/// جسيمات مثمنة حول مراكز بحجم لكل إطار
fn puffs(centers: &[Vec<(V3, f32)>]) -> (Mesh, Vec<Vec<V3>>) {
    let count = centers[0].len();
    let mesh = particle_mesh(count);
    // شكل كل جسيم حول مركزه
    let shape: Vec<V3> = (0..6).map(|k| {
        let c = (0..6).fold([0.0; 3], |s, i| add(s, mesh.pos[i]));
        norm(sub(mesh.pos[k], mul(c, 1.0 / 6.0)))
    }).collect();
    let frames: Vec<Vec<V3>> = centers.iter().map(|f| f.iter().flat_map(|&(c, size)| shape.iter().map(move |&d| add(c, mul(d, size)))).collect()).collect();
    let mut first = mesh;
    first.pos.clone_from(&frames[0]);
    first.rebuild();
    (first, frames)
}

/// دخان (kind 0) أو نار (kind 1): نفثات تصعد وتلتوي وتكبر ثم تختفي
pub fn plume(kind: u32, count: usize, frames: u32, source: V3, spread: f32) -> (Mesh, Vec<Vec<V3>>) {
    let fire = kind == 1;
    let life = if fire { 20.0 } else { 48.0 };
    let mut all = Vec::with_capacity(frames as usize + 1);
    for f in 0..=frames {
        all.push((0..count).map(|i| {
            let s = i as u32 * 7;
            let age = ((f as f32 + rand(s) * life) % life) / life;
            let angle = rand(s + 1) * TAU + age * 3.0 * (rand(s + 2) - 0.5);
            let r = spread * (rand(s + 3).sqrt()) * if fire { 1.0 - age * 0.8 } else { 0.5 + age * 2.0 };
            let rise = if fire { 1.4 * age } else { 2.4 * age };
            let wob = (age * 9.0 + rand(s + 4) * TAU).sin() * 0.08 * age;
            let at = add(source, [angle.cos() * r + wob, rise, angle.sin() * r - wob]);
            let size = if fire { spread * 0.45 * (1.0 - age).max(0.05) } else { spread * (0.25 + age * 0.7) * ((1.0 - age) * 3.0).min(1.0) };
            (at, size.max(0.002))
        }).collect::<Vec<_>>());
    }
    let (mut mesh, frames) = puffs(&all);
    mesh.paint.colors = (0..count).flat_map(|i| {
        let t = rand(i as u32 * 7 + 5);
        let c = if fire { lerp([1.0, 0.18, 0.02], [1.0, 0.85, 0.2], t) } else { lerp([0.35, 0.35, 0.37], [0.75, 0.75, 0.78], t) };
        [c; 6]
    }).collect();
    (mesh, frames)
}

/// غيمة: كرات متلاصقة تنصهر بسطح واحد
pub fn cloud(size: f32, seed: u32) -> Mesh {
    let mut b = gen::Build::default();
    let mut rng = gen::Rng::new(seed);
    for i in 0..14 {
        let t = i as f32 / 13.0 - 0.5;
        let at = [t * size * 1.6, rng.range(-0.05, 0.22) * size * (1.0 - t.abs() * 1.4).max(0.2), rng.range(-0.25, 0.25) * size];
        let r = size * (0.36 - t.abs() * 0.35) * rng.range(0.8, 1.2);
        let ball = Mesh::sphere(9);
        let pos: Vec<V3> = ball.pos.iter().map(|&p| add(at, mul(p, r.max(0.08 * size)))).collect();
        b.append(&Mesh::new(pos, ball.tris.clone()), [0.0; 3], 1.0, 0.0);
    }
    remesh::voxel(&b.mesh(), size / 24.0)
}

/// يكسر المجسم لشظايا (خلايا حول نقاط عشوائية) كل شظية إلها سماكة
pub fn fracture(m: &Mesh, pieces: usize, seed: u32) -> Vec<Mesh> {
    let (lo, hi) = m.bounds();
    let mut rng = gen::Rng::new(seed);
    let seeds: Vec<V3> = (0..pieces.clamp(2, 40)).map(|_| m.pos[(rng.next() * (m.pos.len() - 1) as f32) as usize]).collect();
    let thick = dist(lo, hi) * 0.03;
    let mut faces: Vec<Vec<[u32; 3]>> = vec![Vec::new(); seeds.len()];
    for t in &m.tris {
        let c = mul(add(add(m.pos[t[0] as usize], m.pos[t[1] as usize]), m.pos[t[2] as usize]), 1.0 / 3.0);
        let best = (0..seeds.len()).min_by(|&a, &b| dist(c, seeds[a]).total_cmp(&dist(c, seeds[b]))).unwrap_or(0);
        faces[best].push(*t);
    }
    faces.into_iter().filter(|f| !f.is_empty()).map(|f| {
        let mut map = HashMap::new();
        let mut pos = Vec::new();
        let mut colors = Vec::new();
        let tris: Vec<[u32; 3]> = f.iter().map(|t| t.map(|v| *map.entry(v).or_insert_with(|| {
            pos.push(m.pos[v as usize]);
            colors.push(m.paint.color(v as usize));
            pos.len() as u32 - 1
        }))).collect();
        let shell = Mesh::new(pos, tris);
        let mut solid = ops::solidify(&shell, thick);
        colors.extend(colors.clone());
        solid.paint.colors = colors;
        solid
    }).collect()
}

/// إطار متعامد من ثلاث نقاط (للتحويل لمفاتيح)
fn frame_of(a: V3, b: V3, c: V3) -> [V3; 3] {
    let x = norm(sub(b, a));
    let z = norm(cross(x, sub(c, a)));
    [x, cross(z, x), z]
}

impl Scene {
    fn colliders(&self, skip: u32) -> Vec<Mesh> {
        self.objects.iter().filter(|o| o.visible && o.id != skip && (o.deform.physics.kind == 2 || o.deform.physics.collide)).map(|o| o.mesh.clone()).collect()
    }

    fn add_baked(&mut self, name: &str, mesh: Mesh, frames: Vec<Vec<V3>>) {
        self.add(name, mesh);
        self.object().cache = frames;
    }

    /// يطبق مكدس المعدلات على الأصل
    pub(crate) fn rebuild_nodes(&mut self) {
        let o = &mut self.objects[self.active];
        let Some(base) = &o.deform.base_mesh else { return };
        let mut m = Mesh::new(base.pos.clone(), base.tris.clone());
        m.paint.colors.clone_from(&base.colors);
        m.paint.materials.clone_from(&o.mesh.paint.materials);
        for n in &o.deform.nodes {
            let a = n.amount;
            match n.kind {
                0 => {
                    for _ in 0..(a as u32).clamp(1, 3) {
                        if m.tris.len() < 200_000 {
                            let materials = m.paint.materials.clone();
                            m = crate::edit::subdivide(&m, true);
                            m.paint.materials = materials;
                        }
                    }
                }
                1 => {
                    let moved: Vec<V3> = m.pos.iter().zip(&m.nor).map(|(&p, &nr)| add(p, mul(nr, (gen::noise(p[0] * 4.0, p[1] * 4.0, p[2] * 4.0, 3) - 0.5) * a))).collect();
                    m.pos = moved;
                }
                2 => {
                    let one = m.clone();
                    let (lo, hi) = one.bounds();
                    let step = (hi[0] - lo[0]) * 1.15;
                    for i in 1..(a as usize).clamp(1, 20) {
                        let mut next = one.clone();
                        for p in &mut next.pos {
                            p[0] += step * i as f32;
                        }
                        crate::build_cmd::join(&mut m, &next);
                    }
                }
                3 => {
                    let mut other = m.clone();
                    for p in &mut other.pos {
                        p[0] = 2.0 * a - p[0];
                    }
                    for t in &mut other.tris {
                        t.swap(1, 2);
                    }
                    crate::build_cmd::join(&mut m, &other);
                }
                4 | 5 => {
                    let (lo, hi) = m.bounds();
                    let h = (hi[1] - lo[1]).max(1e-4);
                    for p in &mut m.pos {
                        let u = (p[1] - lo[1]) / h - 0.5;
                        let angle = u * a;
                        *p = if n.kind == 4 { rotate(*p, [0.0, 1.0, 0.0], angle) } else { rotate(*p, [0.0, 0.0, 1.0], angle) };
                    }
                }
                6 => {
                    m.rebuild();
                    let solid = ops::solidify(&m, a.max(0.005));
                    let colors = if m.paint.colors.is_empty() { Vec::new() } else { [m.paint.colors.clone(), m.paint.colors.clone()].concat() };
                    let materials = m.paint.materials.clone();
                    m = solid;
                    m.paint.colors = colors;
                    m.paint.materials = materials;
                }
                7 => {
                    m.rebuild();
                    let (lo, hi) = m.bounds();
                    let size = (dist(lo, hi) / a.clamp(12.0, 160.0)).max(1e-3);
                    m = remesh::voxel(&m, size);
                }
                _ => {}
            }
            m.rebuild();
        }
        o.mesh = m;
        o.multires = Default::default();
        o.version += 1;
        self.selected.clear();
        self.picked.clear();
    }

    pub(crate) fn sim_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let end = self.stage.end.clamp(1, 480);
        let at = self.cursor;
        Some(match name {
            "fluid_sim" => {
                let count = (arg(0, 500.0) as usize).clamp(50, 2500);
                let half = arg(1, 1.0).clamp(0.2, 10.0);
                let radius = arg(2, 0.06).clamp(0.02, 0.5);
                let source = [at[0], at[1].max(1.0), at[2]];
                let meshes = self.colliders(0);
                let shapes: Vec<Shape> = meshes.iter().map(|m| Shape::new(3, &m.pos, m)).collect();
                let frames = fluid(count, end, half, source, radius, &shapes);
                let all: Vec<Vec<(V3, f32)>> = frames.iter().map(|f| f.iter().map(|&p| (p, radius * 1.25)).collect()).collect();
                let (mut mesh, cache) = puffs(&all);
                mesh.paint.colors = vec![[0.15, 0.45, 0.85]; mesh.pos.len()];
                if let Some(m) = crate::paint::Material::preset(10) {
                    mesh.paint.materials = vec![crate::paint::Material { color: [1.0; 3], extra: { let mut e = m.extra; e[3] = 0.0; e[12] = 1.0; e }, ..m }];
                }
                self.add_baked("سائل", mesh, cache);
                true
            }
            "liquid_mesh" => {
                // سطح أملس من جسيمات الإطار الحالي
                let o = &self.objects[self.active];
                let pos = o.cache.get(self.stage.frame as usize).unwrap_or(&o.mesh.pos).clone();
                if o.mesh.tris.is_empty() {
                    return Some(false);
                }
                let mut grown = Mesh::new(pos, o.mesh.tris.clone());
                grown.rebuild();
                let (lo, hi) = grown.bounds();
                let mut surface = remesh::voxel(&grown, (dist(lo, hi) / 110.0).max(0.012));
                if surface.tris.is_empty() {
                    return Some(false);
                }
                surface.paint.materials = o.mesh.paint.materials.clone();
                surface.paint.colors = vec![[0.15, 0.45, 0.85]; surface.pos.len()];
                self.object().visible = false;
                self.add("سطح السائل", surface);
                true
            }
            "smoke_sim" | "fire_sim" => {
                let fire = name == "fire_sim";
                let (mut mesh, cache) = plume(fire as u32, (arg(0, 140.0) as usize).clamp(20, 1200), end, at, arg(1, 0.25).clamp(0.05, 5.0));
                let mut m = crate::paint::Material { color: [1.0; 3], ..Default::default() };
                if fire {
                    m.glow = 0.9;
                    m.emission = [1.0, 0.35, 0.05];
                    m.extra[12] = 0.8;
                } else {
                    m.extra[0] = 1.0;
                    m.extra[2] = 0.0;
                    m.extra[12] = 0.4;
                }
                mesh.paint.materials = vec![m];
                self.add_baked(if fire { "نار" } else { "دخان" }, mesh, cache);
                true
            }
            "cloud_add" => {
                let mut mesh = cloud(arg(0, 2.0).clamp(0.3, 30.0), arg(1, 1.0) as u32);
                for p in &mut mesh.pos {
                    *p = add(*p, at);
                }
                mesh.rebuild();
                let mut m = crate::paint::Material { color: [1.0; 3], ..Default::default() };
                (m.extra[0], m.extra[2], m.extra[9], m.extra[12]) = (1.0, 0.0, 0.3, 0.85);
                mesh.paint.materials = vec![m];
                mesh.paint.colors = vec![[0.95, 0.96, 1.0]; mesh.pos.len()];
                self.add("غيمة", mesh);
                true
            }
            "fracture" => {
                let source = self.objects[self.active].mesh.clone();
                if source.tris.len() < 8 {
                    return Some(false);
                }
                let parts = fracture(&source, arg(0, 12.0) as usize, arg(1, 1.0) as u32);
                if parts.len() < 2 || self.objects.len() + parts.len() > 250 {
                    return Some(false);
                }
                self.object().visible = false;
                for part in parts {
                    self.add("شظية", part);
                    let p = &mut self.object().deform.physics;
                    (p.kind, p.shape, p.bounce, p.friction) = (1, 2, 0.25, 0.7);
                }
                true
            }
            "crowd_add" => {
                let count = (arg(0, 9.0) as usize).clamp(2, 60);
                let spacing = arg(1, 1.6).clamp(0.2, 50.0);
                let walk = arg(2, 0.0);
                let index = self.active;
                if self.objects[index].cache.is_empty() && !self.rig.actions.is_empty() {
                    self.motion_command("cache_anim", &[]);
                }
                let source = (self.objects[index].mesh.clone(), self.objects[index].cache.clone());
                if self.objects.len() + count > 250 || source.0.tris.len() * count > 1_500_000 {
                    return Some(false);
                }
                let side = (count as f32).sqrt().ceil() as usize;
                for i in 0..count {
                    let s = i as u32 * 11 + 1;
                    let shift = [((i % side) as f32 - side as f32 / 2.0 + rand(s) * 0.4) * spacing, 0.0, -((i / side) as f32 + 1.0 + rand(s + 1) * 0.4) * spacing];
                    let phase = (rand(s + 2) * 24.0) as usize;
                    let mut mesh = source.0.clone();
                    for p in &mut mesh.pos {
                        *p = add(*p, shift);
                    }
                    mesh.rebuild();
                    let frames: Vec<Vec<V3>> = if source.1.is_empty() {
                        Vec::new()
                    } else {
                        (0..source.1.len()).map(|f| {
                            let from = &source.1[(f + phase) % source.1.len()];
                            let go = [0.0, 0.0, walk * f as f32 / 24.0];
                            from.iter().map(|&p| add(p, add(shift, go))).collect()
                        }).collect()
                    };
                    self.add_baked("فرد بالزحام", mesh, frames);
                }
                true
            }
            "vehicle_add" => {
                let (speed, steer) = (arg(0, 2.5).clamp(-30.0, 30.0), arg(1, 0.0).clamp(-1.5, 1.5));
                let ground: Vec<Mesh> = self.objects.iter().filter(|o| o.visible && o.deform.physics.kind == 2).map(|o| o.mesh.clone()).collect();
                let floor = |x: f32, z: f32| ground.iter().filter_map(|m| crate::motion::ray_down(m, x, z)).fold(0.0f32, f32::max);
                // المسار: موقع واتجاه لكل إطار
                let mut track = Vec::with_capacity(end as usize + 1);
                let (mut pos, mut head, mut roll) = (at, 0.0f32, 0.0f32);
                for _ in 0..=end {
                    let fwd = [head.sin(), 0.0, head.cos()];
                    let right = [head.cos(), 0.0, -head.sin()];
                    let h = |f: f32, s: f32| floor(pos[0] + fwd[0] * f + right[0] * s, pos[2] + fwd[2] * f + right[2] * s);
                    let (front, back, left, rgt) = (h(0.55, 0.0), h(-0.55, 0.0), h(0.0, -0.4), h(0.0, 0.4));
                    let pitch = ((back - front) / 1.1).atan();
                    let lean = ((rgt - left) / 0.8).atan() + steer * speed * 0.02;
                    track.push(([pos[0], (front + back + left + rgt) / 4.0, pos[2]], head, pitch, lean, roll));
                    pos = add(pos, mul(fwd, speed / 24.0));
                    head += steer * speed / 24.0 * 0.6;
                    roll += speed / 24.0 / 0.25;
                }
                let place = |local: V3, t: &(V3, f32, f32, f32, f32)| {
                    let v = rotate(local, [0.0, 0.0, 1.0], t.3);
                    let v = rotate(v, [1.0, 0.0, 0.0], t.2);
                    add(t.0, rotate(v, [0.0, 1.0, 0.0], t.1))
                };
                let mut body = gen::Build::default();
                body.cuboid([-0.42, 0.2, -0.75], [0.42, 0.52, 0.75], [0.85, 0.15, 0.12]);
                body.cuboid([-0.36, 0.52, -0.42], [0.36, 0.82, 0.22], [0.65, 0.82, 0.92]);
                let mut wheels = Vec::new();
                for x in [-0.48f32, 0.48] {
                    for z in [-0.5f32, 0.5] {
                        let mut w = gen::cylinder(0.25, 0.14, 20);
                        for p in &mut w.pos {
                            *p = rotate(*p, [0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
                        }
                        // علامة حتى يبين الدوران
                        w.paint.colors = w.pos.iter().map(|p| if p[1] > 0.12 && p[2].abs() < 0.08 { [0.8; 3] } else { [0.07; 3] }).collect();
                        w.rebuild();
                        wheels.push(([x, 0.25, z], w));
                    }
                }
                let body = body.mesh();
                let frames: Vec<Vec<V3>> = track.iter().map(|t| body.pos.iter().map(|&p| place(p, t)).collect()).collect();
                let mut first = body.clone();
                first.pos.clone_from(&frames[0]);
                first.rebuild();
                self.add_baked("سيارة", first, frames);
                for (hub, w) in wheels {
                    let frames: Vec<Vec<V3>> = track.iter().map(|t| {
                        let turn = if hub[2] > 0.0 { steer * 0.5 } else { 0.0 };
                        w.pos.iter().map(|&p| place(add(hub, rotate(rotate(p, [1.0, 0.0, 0.0], t.4), [0.0, 1.0, 0.0], turn)), t)).collect()
                    }).collect();
                    let mut first = w.clone();
                    first.pos.clone_from(&frames[0]);
                    first.rebuild();
                    self.add_baked("عجلة", first, frames);
                }
                true
            }
            "phys_keys" => {
                // كل مجسم إله كاش صلب يصير عظم بمفاتيح حقيقية
                let mut made = 0;
                for i in 0..self.objects.len() {
                    let o = &self.objects[i];
                    if o.cache.len() < 2 || o.deform.physics.kind != 1 || o.mesh.pos.len() < 3 {
                        continue;
                    }
                    let first = o.cache[0].clone();
                    let n = first.len();
                    let p0 = 0;
                    let p1 = (0..n).max_by(|&a, &b| dist(first[p0], first[a]).total_cmp(&dist(first[p0], first[b]))).unwrap_or(1);
                    let axis = norm(sub(first[p1], first[p0]));
                    let p2 = (0..n).max_by(|&a, &b| len(cross(axis, sub(first[a], first[p0]))).total_cmp(&len(cross(axis, sub(first[b], first[p0]))))).unwrap_or(2);
                    let rest_frame = frame_of(first[p0], first[p1], first[p2]);
                    let center = mul(first.iter().fold([0.0; 3], |s, &p| add(s, p)), 1.0 / n as f32);
                    let name = format!("فيزياء {}", o.id);
                    let cache = o.cache.clone();
                    self.rig.bones.push(Bone { name: name.clone(), head: center, tail: add(center, [0.0, 0.2, 0.0]), segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.1, ..Default::default() });
                    self.rig.pose.push(Pose::default());
                    let bone = self.rig.bones.len() - 1;
                    if self.rig.actions.is_empty() {
                        self.rig.actions.push(Action::new("حركة".into()));
                        self.rig.action = 0;
                    }
                    let act = self.rig.action.min(self.rig.actions.len() - 1);
                    let rest = crate::affine::M { t: [0.0; 3], ..rig::rest(&self.rig.bones[bone]) };
                    for (f, frame) in cache.iter().enumerate() {
                        let now = frame_of(frame[p0], frame[p1], frame[p2]);
                        // الدوران من إطار الراحة لإطار الآن
                        let turn = |v: V3| (0..3).fold([0.0; 3], |s, k| add(s, mul(now[k], dot(v, rest_frame[k]))));
                        let world = crate::affine::M { x: turn([1.0, 0.0, 0.0]), y: turn([0.0, 1.0, 0.0]), z: turn([0.0, 0.0, 1.0]), t: [0.0; 3] };
                        let local = rest.inverse().mul(&world).mul(&rest);
                        let moved = mul(frame.iter().fold([0.0; 3], |s, &p| add(s, p)), 1.0 / n as f32);
                        let loc = rest.inverse().dir(sub(moved, center));
                        for (k, v) in loc.into_iter().chain(local.euler()).enumerate() {
                            self.rig.actions[act].channel(Target { kind: 0, id: bone as u32, prop: k as u8 }).set(f as f32, v);
                        }
                    }
                    let o = &mut self.objects[i];
                    o.mesh.pos = first;
                    o.mesh.rebuild();
                    o.cache.clear();
                    o.deform.physics.kind = 0;
                    o.deform.groups = vec![Group { name, w: vec![1.0; n], locked: false }];
                    o.version += 1;
                    made += 1;
                }
                if made == 0 {
                    return Some(false);
                }
                self.animate(self.stage.frame as f32);
                true
            }
            "cache_time" => {
                // أكبر من ١ أبطأ
                let k = arg(0, 2.0).clamp(0.1, 10.0);
                let o = self.object();
                if o.cache.len() < 2 {
                    return Some(false);
                }
                let n = ((o.cache.len() - 1) as f32 * k).round().min(960.0) as usize;
                let old = std::mem::take(&mut o.cache);
                o.cache = (0..=n).map(|f| {
                    let x = (f as f32 / k).min((old.len() - 1) as f32);
                    let (i, u) = (x as usize, x.fract());
                    let next = (i + 1).min(old.len() - 1);
                    old[i].iter().zip(&old[next]).map(|(&a, &b)| lerp(a, b, u)).collect()
                }).collect();
                true
            }
            "cache_shift" => {
                let shift = arg(0, 12.0) as i64;
                let o = self.object();
                if o.cache.is_empty() {
                    return Some(false);
                }
                if shift >= 0 {
                    let first = o.cache[0].clone();
                    o.cache.splice(0..0, std::iter::repeat_n(first, (shift as usize).min(480)));
                } else {
                    let cut = (-shift as usize).min(o.cache.len() - 1);
                    o.cache.drain(..cut);
                }
                true
            }
            "cache_loop" => {
                let o = self.object();
                if o.cache.len() < 2 || o.cache.len() > 480 {
                    return Some(false);
                }
                let back: Vec<Vec<V3>> = o.cache.iter().rev().skip(1).cloned().collect();
                o.cache.extend(back);
                true
            }
            "cache_clear" => {
                for o in &mut self.objects {
                    if !o.cache.is_empty() {
                        o.cache.clear();
                        o.version += 1;
                    }
                }
                true
            }
            "link_add" => {
                let count = (arg(0, 3.0) as usize).clamp(1, 40);
                let spacing = arg(1, 2.2);
                let source = self.objects[self.active].id;
                let name = format!("نسخة {}", self.objects[self.active].name);
                let mesh = self.objects[self.active].mesh.clone();
                if self.objects.len() + count > 250 || mesh.tris.len() * count > 1_500_000 {
                    return Some(false);
                }
                for i in 1..=count {
                    let offset = [spacing * i as f32, 0.0, 0.0];
                    let mut copy = mesh.clone();
                    for p in &mut copy.pos {
                        *p = add(*p, offset);
                    }
                    copy.rebuild();
                    self.add(&name, copy);
                    let version = self.objects.iter().find(|o| o.id == source).map_or(0, |o| o.version);
                    self.object().deform.link = Some((source, offset, version));
                }
                self.active = self.objects.iter().position(|o| o.id == source).unwrap_or(0);
                true
            }
            "link_update" => {
                // النسخ ترجع تطابق الأصل
                let mut changed = false;
                for i in 0..self.objects.len() {
                    let Some((source, offset, _)) = self.objects[i].deform.link else { continue };
                    let Some(s) = self.objects.iter().find(|o| o.id == source) else { continue };
                    let (mut mesh, version) = (s.mesh.clone(), s.version);
                    for p in &mut mesh.pos {
                        *p = add(*p, offset);
                    }
                    mesh.rebuild();
                    let o = &mut self.objects[i];
                    o.mesh = mesh;
                    o.version += 1;
                    o.deform.link = Some((source, offset, version));
                    changed = true;
                }
                changed
            }
            "link_break" => {
                self.object().deform.link.take().is_some()
            }
            "node_add" => {
                let kind = (arg(0, 0.0) as u8).min(8);
                let amount = arg(1, [1.0, 0.2, 3.0, 0.0, 1.5, 1.0, 0.08, 64.0, 0.12][kind as usize]);
                let o = self.object();
                if o.deform.base_mesh.is_none() {
                    o.deform.base_mesh = Some(Base { pos: o.mesh.pos.clone(), tris: o.mesh.tris.clone(), colors: o.mesh.paint.colors.clone() });
                }
                o.deform.nodes.push(Node { kind, amount });
                self.rebuild_nodes();
                true
            }
            "node_set" => {
                let Some(n) = self.objects[self.active].deform.nodes.get_mut(arg(0, 0.0) as usize) else { return Some(false) };
                n.amount = arg(1, n.amount);
                self.rebuild_nodes();
                true
            }
            "node_delete" => {
                let i = arg(0, 0.0) as usize;
                let o = self.object();
                if i >= o.deform.nodes.len() {
                    return Some(false);
                }
                o.deform.nodes.remove(i);
                self.rebuild_nodes();
                if self.objects[self.active].deform.nodes.is_empty() {
                    self.object().deform.base_mesh = None;
                }
                true
            }
            "node_apply" => {
                let o = self.object();
                o.deform.nodes.clear();
                o.deform.base_mesh.take().is_some()
            }
            _ => return None,
        })
    }
}
