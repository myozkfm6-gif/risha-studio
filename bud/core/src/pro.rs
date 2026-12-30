//! أدوات متقدمة: خصائص الهندسة، قيود دقيقة، خامات بطبقات، بروز من صورة، خصلات وريش.
use crate::math::*;
use crate::mesh::Mesh;
use crate::paint::{self, Material};
use crate::scene::Scene;
use serde::{Deserialize, Serialize};

/// خاصية رقم لكل رأس (0..1) مثل Geometry Attributes
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Attr {
    pub name: String,
    pub data: Vec<f32>,
}

/// قيد دقيق يبقى محفوظ: 0 طول بين رأسين، 1 محاذاة على محور، 2 زاوية بثلاث رؤوس، 3 تساوي طولين
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Cad {
    pub kind: u8,
    pub verts: Vec<u32>,
    pub value: f32,
}

fn unit_range(data: &mut [f32]) {
    let (lo, hi) = data.iter().fold((f32::MAX, f32::MIN), |a, &v| (a.0.min(v), a.1.max(v)));
    for v in data {
        *v = if hi - lo > 1e-6 { (*v - lo) / (hi - lo) } else { 0.0 };
    }
}

/// 0 الارتفاع، 1 الانحناء، 2 القناع، 3 ضجيج، 4 البعد عن المؤشر
pub fn attribute(m: &Mesh, kind: usize, cursor: V3) -> Option<Attr> {
    let n = m.pos.len();
    let mut data: Vec<f32> = match kind {
        0 => m.pos.iter().map(|p| p[1]).collect(),
        1 => (0..n)
            .map(|v| {
                let near = m.near.get(v);
                if near.is_empty() { return 0.0; }
                near.iter().map(|&u| -dot(norm(sub(m.pos[u as usize], m.pos[v])), m.nor[v])).sum::<f32>() / near.len() as f32
            })
            .collect(),
        2 => m.mask.clone(),
        3 => m.pos.iter().map(|p| paint::pattern_at(2, *p, 4.0, [0.0, 1.0, 0.0])).collect(),
        4 => m.pos.iter().map(|p| dist(*p, cursor)).collect(),
        _ => return None,
    };
    if kind != 2 {
        unit_range(&mut data);
    }
    Some(Attr { name: ["ارتفاع", "انحناء", "قناع", "ضجيج", "بعد"][kind].into(), data })
}

fn heat(t: f32) -> V3 {
    let k = |c: f32| (1.5 - (4.0 * t - c).abs()).clamp(0.0, 1.0);
    [k(3.0), k(2.0), k(1.0)]
}

/// يحل القيود بالتكرار
pub fn solve(m: &mut Mesh, list: &[Cad], rounds: usize) -> bool {
    let n = m.pos.len();
    if list.is_empty() || list.iter().any(|c| c.verts.iter().any(|&v| v as usize >= n)) {
        return false;
    }
    for _ in 0..rounds {
        for c in list {
            let v: Vec<usize> = c.verts.iter().map(|&v| v as usize).collect();
            match c.kind {
                0 if v.len() >= 2 => set_length(&mut m.pos, v[0], v[1], c.value),
                1 if v.len() >= 2 => {
                    let axis = (c.value as usize).min(2);
                    let mean = v.iter().map(|&i| m.pos[i][axis]).sum::<f32>() / v.len() as f32;
                    for &i in &v {
                        m.pos[i][axis] = mean;
                    }
                }
                2 if v.len() >= 3 => {
                    let (a, b, d) = (sub(m.pos[v[0]], m.pos[v[1]]), sub(m.pos[v[2]], m.pos[v[1]]), c.value.to_radians());
                    let side = norm(sub(b, mul(norm(a), dot(b, norm(a)))));
                    if len(side) > 0.5 {
                        let target = add(mul(norm(a), d.cos()), mul(side, d.sin()));
                        m.pos[v[2]] = add(m.pos[v[1]], mul(target, len(b)));
                    }
                }
                3 if v.len() >= 4 => {
                    let mean = (dist(m.pos[v[0]], m.pos[v[1]]) + dist(m.pos[v[2]], m.pos[v[3]])) * 0.5;
                    set_length(&mut m.pos, v[0], v[1], mean);
                    set_length(&mut m.pos, v[2], v[3], mean);
                }
                _ => {}
            }
        }
    }
    m.rebuild();
    true
}

fn set_length(pos: &mut [V3], a: usize, b: usize, value: f32) {
    let d = sub(pos[b], pos[a]);
    let now = len(d);
    if now > 1e-6 {
        let fix = mul(d, (now - value.max(0.0)) / now * 0.5);
        pos[a] = add(pos[a], fix);
        pos[b] = sub(pos[b], fix);
    }
}

/// بروز حقيقي من إضاءة صورة النسيج على طول العمودي
pub fn displace_from_image(m: &mut Mesh, strength: f32) -> bool {
    let res = paint::side(&m.paint.texture);
    if res == 0 || m.paint.uv.len() != m.tris.len() * 3 {
        return false;
    }
    let mut sum = vec![(0.0f32, 0u32); m.pos.len()];
    for (f, t) in m.tris.iter().enumerate() {
        for c in 0..3 {
            let uv = m.paint.uv[f * 3 + c];
            let x = ((uv[0].clamp(0.0, 1.0) * (res - 1) as f32) as usize).min(res - 1);
            let y = ((uv[1].clamp(0.0, 1.0) * (res - 1) as f32) as usize).min(res - 1);
            let p = &m.paint.texture[(y * res + x) * 4..];
            let light = (p[0] as f32 * 0.3 + p[1] as f32 * 0.6 + p[2] as f32 * 0.1) / 255.0;
            let s = &mut sum[t[c] as usize];
            (s.0, s.1) = (s.0 + light, s.1 + 1);
        }
    }
    for v in 0..m.pos.len() {
        if sum[v].1 > 0 {
            let h = (sum[v].0 / sum[v].1 as f32 - 0.5) * strength * (1.0 - m.mask[v]);
            m.pos[v] = add(m.pos[v], mul(m.nor[v], h));
        }
    }
    m.rebuild();
    true
}

/// خصلة (شريط مدبب) أو ريشة (ورقة عريضة بساق) على طول مسار
fn strand(pos: &mut Vec<V3>, tris: &mut Vec<[u32; 3]>, path: &[V3], side: V3, width: f32, feather: bool) {
    let first = pos.len() as u32;
    let n = path.len();
    for (i, p) in path.iter().enumerate() {
        let t = i as f32 / (n - 1) as f32;
        let w = width * if feather { (std::f32::consts::PI * (0.08 + 0.92 * t)).sin().max(0.04) * 3.0 } else { 1.0 - 0.9 * t };
        pos.push(sub(*p, mul(side, w)));
        pos.push(add(*p, mul(cross(side, norm(sub(path[(i + 1).min(n - 1)], path[i.saturating_sub(1)]))), w * if feather { 0.12 } else { 0.7 })));
        pos.push(add(*p, mul(side, w)));
    }
    for i in 0..(n - 1) as u32 {
        let a = first + i * 3;
        for k in 0..2 {
            let (p, q) = (a + k, a + k + 1);
            // وجهين حتى تنشاف من الجهتين
            tris.extend([[p, q, p + 3], [q, q + 3, p + 3], [q, p, p + 3], [q + 3, q, p + 3]]);
        }
    }
}

/// خصلات موجهة: تنبت على المجسم (على القناع إذا موجود)، تنسدل بالجاذبية وتتمشط باتجاه
#[allow(clippy::too_many_arguments)]
pub fn groom(m: &Mesh, count: usize, length: f32, width: f32, droop: f32, comb: V3, clump: f32, feather: bool) -> Option<Mesh> {
    let masked = m.mask.iter().any(|&v| v > 0.5);
    let faces: Vec<usize> = (0..m.tris.len()).filter(|&f| !masked || m.tris[f].iter().any(|&v| m.mask[v as usize] > 0.5)).collect();
    let area = |f: usize| {
        let p = m.tris[f].map(|v| m.pos[v as usize]);
        len(cross(sub(p[1], p[0]), sub(p[2], p[0]))) * 0.5
    };
    let total: f32 = faces.iter().map(|&f| area(f)).sum();
    if total <= 0.0 {
        return None;
    }
    let count = count.clamp(10, 6000);
    let guides = (count / 40).max(1);
    let mut roots = Vec::with_capacity(count);
    let (mut acc, mut k) = (0.0, 0);
    for &f in &faces {
        acc += area(f);
        while k < count && (k as f32 + 0.5) / count as f32 * total <= acc {
            let (mut a, mut b) = (crate::physics::rand(k as u32 * 3 + 1), crate::physics::rand(k as u32 * 3 + 2));
            if a + b > 1.0 {
                (a, b) = (1.0 - a, 1.0 - b);
            }
            let t = m.tris[f].map(|v| v as usize);
            let mix = |x: &[V3]| add(add(mul(x[t[0]], 1.0 - a - b), mul(x[t[1]], a)), mul(x[t[2]], b));
            roots.push((mix(&m.pos), norm(mix(&m.nor))));
            k += 1;
        }
    }
    let path = |root: V3, normal: V3| -> Vec<V3> {
        let mut p = root;
        let mut dir = normal;
        let mut out = vec![root];
        for _ in 0..5 {
            dir = norm(add(add(dir, mul(comb, 0.35)), [0.0, -droop * 0.45, 0.0]));
            p = add(p, mul(dir, length / 5.0));
            out.push(p);
        }
        out
    };
    let leaders: Vec<(V3, Vec<V3>)> = roots.iter().step_by((roots.len() / guides).max(1)).map(|r| (r.0, path(r.0, r.1))).collect();
    let (mut pos, mut tris) = (Vec::new(), Vec::new());
    for (i, &(root, normal)) in roots.iter().enumerate() {
        let mut p = path(root, normal);
        if clump > 0.0 {
            if let Some(g) = leaders.iter().min_by(|a, b| dist(a.0, root).total_cmp(&dist(b.0, root))) {
                for j in 1..p.len() {
                    let t = clump.clamp(0.0, 1.0) * j as f32 / (p.len() - 1) as f32;
                    p[j] = lerp(p[j], g.1[j], t);
                }
            }
        }
        let mut side = cross(normal, norm(sub(p[1], p[0])));
        if len(side) < 0.1 {
            side = cross(normal, if normal[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] });
        }
        let wobble = 0.8 + 0.4 * crate::physics::rand(i as u32 + 77);
        strand(&mut pos, &mut tris, &p, norm(side), width * wobble, feather);
    }
    Some(Mesh::new(pos, tris))
}

/// يخلط خامة جاهزة فوق ألوان الرؤوس بمقدار القناع (خاصية) أو على الكل
pub fn material_layer(m: &mut Mesh, preset: usize, mask: Option<&[f32]>, opacity: f32) -> bool {
    let Some(top) = Material::preset(preset) else { return false };
    // أول طبقة: نخبز الخامة الحالية على الرؤوس
    if m.paint.colors.len() != m.pos.len() || m.paint.materials.iter().any(|x| x.color != [1.0; 3] || x.extra[3] != 0.0) || m.paint.materials.is_empty() {
        paint::bake(m, false);
    }
    for v in 0..m.pos.len() {
        let k = opacity.clamp(0.0, 1.0) * mask.map_or(1.0, |a| a.get(v).copied().unwrap_or(0.0));
        let pattern = paint::pattern_at(top.extra[3] as u32, m.pos[v], top.extra[4], m.nor[v]);
        let c = lerp(top.color, [top.extra[5], top.extra[6], top.extra[7]], pattern);
        m.paint.colors[v] = lerp(m.paint.colors[v], c, k);
    }
    true
}

impl Scene {
    pub(crate) fn pro_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let i = arg(0, 0.0).max(0.0) as usize;
        let cursor = self.cursor;
        let picked = self.picked.clone();
        Some(match name {
            "shape_mode" => {
                let Some(s) = self.object().deform.shapes.get_mut(i) else { return Some(false) };
                s.mode = (s.mode + 1) % 4;
                true
            }
            "skin_slide" => {
                self.object().deform.slide = arg(0, 0.5).clamp(0.0, 1.0);
                true
            }
            "attr_new" => {
                let o = self.object();
                let Some(at) = attribute(&o.mesh, i, cursor) else { return Some(false) };
                o.deform.attrs.retain(|x| x.name != at.name);
                o.deform.attrs.push(at);
                true
            }
            "attr_show" | "attr_mask" | "attr_displace" => {
                let o = &self.objects[self.active];
                let Some(at) = o.deform.attrs.get(i).filter(|x| x.data.len() == o.mesh.pos.len()).cloned() else { return Some(false) };
                let amount = arg(1, 0.15).clamp(-2.0, 2.0);
                self.change("خاصية", |m| match name {
                    "attr_show" => m.paint.colors = at.data.iter().map(|&t| heat(t)).collect(),
                    "attr_mask" => m.mask = at.data.clone(),
                    _ => {
                        for v in 0..m.pos.len() {
                            m.pos[v] = add(m.pos[v], mul(m.nor[v], at.data[v] * amount));
                        }
                        m.rebuild();
                    }
                });
                true
            }
            "attr_delete" => {
                let d = &mut self.object().deform;
                if i >= d.attrs.len() { return Some(false); }
                d.attrs.remove(i);
                true
            }
            "cad_add" => {
                let kind = i as u8;
                let need = [2, 2, 3, 4];
                if kind > 3 || picked.len() < need[kind as usize] { return Some(false); }
                let n = self.object().mesh.pos.len();
                if picked.iter().any(|&v| v as usize >= n) { return Some(false); }
                let p: Vec<V3> = picked.iter().map(|&v| self.object().mesh.pos[v as usize]).collect();
                let value = if a.len() > 1 {
                    arg(1, 0.0)
                } else if kind == 0 {
                    dist(p[0], p[1])
                } else if kind == 1 {
                    1.0
                } else {
                    90.0
                };
                let verts = if kind == 1 { picked.clone() } else { picked[..need[kind as usize]].to_vec() };
                self.object().deform.cad.push(Cad { kind, verts, value });
                let list = self.object().deform.cad.clone();
                self.change("قيد دقيق", |m| { solve(m, &list, 32); });
                true
            }
            "cad_solve" => {
                let list = self.object().deform.cad.clone();
                if list.is_empty() { return Some(false); }
                self.change("قيود", |m| { solve(m, &list, 64); });
                true
            }
            "cad_clear" => {
                self.object().deform.cad.clear();
                true
            }
            "image_displace" => {
                let mut m = self.object().mesh.clone();
                if !displace_from_image(&mut m, arg(0, 0.2).clamp(-2.0, 2.0)) { return Some(false); }
                self.change("بروز من صورة", |x| *x = m);
                true
            }
            "groom" | "feathers" => {
                let feather = name == "feathers";
                let comb = [arg(3, 0.0), arg(4, 0.0), arg(5, 0.0)];
                let o = &self.objects[self.active];
                let hair = groom(&o.mesh, arg(0, if feather { 250.0 } else { 900.0 }) as usize, arg(1, 0.3).clamp(0.02, 3.0),
                    if feather { 0.018 } else { 0.006 }, arg(2, 0.6).clamp(-1.0, 3.0), comb, arg(6, if feather { 0.0 } else { 0.5 }), feather);
                let Some(mut hair) = hair else { return Some(false) };
                let color = self.color;
                hair.paint.colors = vec![color; hair.pos.len()];
                self.add(if feather { "ريش" } else { "خصلات" }, hair);
                true
            }
            "material_layer" => {
                let o = &self.objects[self.active];
                let mask = a.get(1).filter(|v| **v >= 0.0).and_then(|v| o.deform.attrs.get(*v as usize)).map(|x| x.data.clone());
                let mut m = o.mesh.clone();
                if !material_layer(&mut m, i, mask.as_deref(), arg(2, 1.0)) { return Some(false); }
                self.change("طبقة خامة", |x| *x = m);
                true
            }
            _ => return None,
        })
    }
}
