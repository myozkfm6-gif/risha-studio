//! العقد: عقد الخامة، منطقة محاكاة هندسية، عقد تركيب الصورة، والتلوين الإسقاطي.
use crate::math::*;
use crate::mesh::Mesh;
use crate::paint;
use crate::scene::Scene;
use serde::{Deserialize, Serialize};

/// عقدة خامة: مدخلين a وb أرقام عقد قبلها (-1 = بدون)
#[derive(Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ShaderNode {
    pub kind: u8,
    pub a: i32,
    pub b: i32,
    pub color: V3,
    pub value: f32,
}

pub const SHADER_KINDS: [&str; 10] = ["لون", "ضوضاء", "مربعات", "تدرج", "مزج", "ضرب", "جمع", "عكس", "منحدر ألوان", "خاصية"];

/// يقيّم الشبكة بنقطة: العقد تنحسب بالترتيب، والناتج آخر عقدة
pub fn shade(nodes: &[ShaderNode], p: V3, normal: V3, attr: f32) -> V3 {
    let mut out: Vec<V3> = Vec::with_capacity(nodes.len());
    for n in nodes {
        let get = |i: i32, other: V3| usize::try_from(i).ok().and_then(|i| out.get(i).copied()).unwrap_or(other);
        let (a, b) = (get(n.a, n.color), get(n.b, [1.0; 3]));
        let scale = if n.value > 0.0 { n.value } else { 4.0 };
        let grey = |v: f32| [v, v, v];
        out.push(match n.kind {
            0 => n.color,
            1 => grey(paint::pattern_at(2, p, scale, normal)),
            2 => grey(paint::pattern_at(1, p, scale, normal)),
            3 => grey((p[(n.value as usize).min(2)] * 0.5 + 0.5).clamp(0.0, 1.0)),
            // المعامل من المدخل b إذا موصول، وإلا من القيمة
            4 => lerp(a, n.color, usize::try_from(n.b).ok().and_then(|i| out.get(i)).map_or(n.value, |v| v[0]).clamp(0.0, 1.0)),
            5 => [a[0] * b[0], a[1] * b[1], a[2] * b[2]],
            6 => add(a, b),
            7 => [1.0 - a[0], 1.0 - a[1], 1.0 - a[2]],
            8 => lerp(n.color, b, ((a[0] - 0.5) * (1.0 + n.value) + 0.5).clamp(0.0, 1.0)),
            _ => grey(attr),
        }.map(|v| v.clamp(0.0, 1.0)));
    }
    out.last().copied().unwrap_or([1.0; 3])
}

/// منطقة محاكاة: كل إطار يبني على الإطار الي قبله
/// 0 ذوبان، 1 انجراف بالضوضاء، 2 تنعيم متزايد، 3 نمو على العمودي، 4 تموج
pub fn simulate(m: &Mesh, rule: u8, strength: f32, frames: u32, floor: f32) -> Vec<Vec<V3>> {
    let mut state = m.pos.clone();
    let mut out = vec![state.clone()];
    let s = strength.clamp(0.01, 2.0);
    for f in 1..=frames.clamp(1, 480) {
        let from = state.clone();
        for v in 0..state.len() {
            let free = 1.0 - m.mask.get(v).copied().unwrap_or(0.0);
            let p = from[v];
            let step = match rule {
                0 => {
                    // الأعلى ينزل أسرع، وعلى الأرض ينفرش
                    let fall = (0.01 + 0.02 * (p[1] - floor).max(0.0)) * s;
                    if p[1] - fall > floor { [0.0, -fall, 0.0] } else { [p[0] * 0.01 * s, floor - p[1], p[2] * 0.01 * s] }
                }
                1 => {
                    let t = f as f32 * 0.07;
                    let n = |o: f32| paint::pattern_at(2, [p[0] + o, p[1] - t, p[2]], 2.0, [0.0, 1.0, 0.0]) - 0.5;
                    mul([n(0.0), n(5.2), n(9.7)], 0.05 * s)
                }
                2 => {
                    let near = m.near.get(v);
                    if near.is_empty() { [0.0; 3] } else {
                        let avg = mul(near.iter().fold([0.0; 3], |x, &u| add(x, from[u as usize])), 1.0 / near.len() as f32);
                        mul(sub(avg, p), (0.3 * s).min(0.9))
                    }
                }
                3 => mul(m.nor[v], 0.006 * s * paint::pattern_at(2, m.pos[v], 3.0, m.nor[v])),
                _ => {
                    let wave = |k: f32| (len([m.pos[v][0], 0.0, m.pos[v][2]]) * 8.0 - k * 0.4).sin() * 0.04 * s;
                    [0.0, wave(f as f32) - wave(f as f32 - 1.0), 0.0]
                }
            };
            state[v] = add(p, mul(step, free));
        }
        out.push(state.clone());
    }
    out
}

/// عقد تركيب الصورة: (النوع، القوة)
/// 0 تغويش، 1 توهج، 2 إطار مظلم، 3 إضاءة، 4 تباين، 5 إشباع، 6 دفء، 7 حبيبات، 8 حدة، 9 انزياح ألوان
pub fn composite(rgba: &mut [u8], w: usize, h: usize, chain: &[(u8, f32)]) -> bool {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || rgba.len() < w * h * 4 {
        return false;
    }
    let mut img: Vec<V3> = (0..w * h).map(|i| [0, 1, 2].map(|c| rgba[i * 4 + c] as f32 / 255.0)).collect();
    let blur = |src: &[V3], r: usize| {
        let r = r.max(1);
        let pass = |src: &[V3], horizontal: bool| {
            let (outer, inner) = if horizontal { (h, w) } else { (w, h) };
            let at = |o: usize, i: usize| if horizontal { o * w + i } else { i * w + o };
            let mut dst = vec![[0.0; 3]; w * h];
            for o in 0..outer {
                let pick = |i: isize| src[at(o, i.clamp(0, inner as isize - 1) as usize)];
                let mut sum = (-(r as isize)..=r as isize).fold([0.0; 3], |a, i| add(a, pick(i)));
                for i in 0..inner {
                    dst[at(o, i)] = mul(sum, 1.0 / (2 * r + 1) as f32);
                    sum = add(sum, sub(pick((i + r + 1) as isize), pick(i as isize - r as isize)));
                }
            }
            dst
        };
        pass(&pass(src, true), false)
    };
    let luma = |c: V3| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
    for &(kind, k) in chain.iter().take(16) {
        match kind {
            0 => img = blur(&img, (k.abs() * w as f32 * 0.01) as usize),
            1 => {
                let bright: Vec<V3> = img.iter().map(|&c| mul(c, ((luma(c) - 0.65) * 3.0).clamp(0.0, 1.0))).collect();
                let soft = blur(&bright, w / 60);
                for (c, g) in img.iter_mut().zip(soft) {
                    *c = add(*c, mul(g, k));
                }
            }
            2 | 7 => {
                for (i, c) in img.iter_mut().enumerate() {
                    if kind == 2 {
                        let (x, y) = ((i % w) as f32 / w as f32 - 0.5, (i / w) as f32 / h as f32 - 0.5);
                        *c = mul(*c, 1.0 - (k * (x * x + y * y) * 2.0).clamp(0.0, 1.0));
                    } else {
                        let g = (crate::physics::rand(i as u32) - 0.5) * k * 0.2;
                        *c = c.map(|v| v + g);
                    }
                }
            }
            3 => img.iter_mut().for_each(|c| *c = mul(*c, 1.0 + k)),
            4 => img.iter_mut().for_each(|c| *c = c.map(|v| (v - 0.5) * (1.0 + k) + 0.5)),
            5 => img.iter_mut().for_each(|c| { let l = luma(*c); *c = c.map(|v| l + (v - l) * (1.0 + k)); }),
            6 => img.iter_mut().for_each(|c| *c = [c[0] * (1.0 + k * 0.15), c[1], c[2] * (1.0 - k * 0.15)]),
            8 => {
                let soft = blur(&img, 1);
                for (c, s) in img.iter_mut().zip(soft) {
                    *c = add(*c, mul(sub(*c, s), k));
                }
            }
            9 => {
                let from = img.clone();
                let shift = (k * w as f32 * 0.005) as isize;
                for y in 0..h {
                    for x in 0..w {
                        let pick = |d: isize| from[y * w + (x as isize + d).clamp(0, w as isize - 1) as usize];
                        img[y * w + x][0] = pick(shift)[0];
                        img[y * w + x][2] = pick(-shift)[2];
                    }
                }
            }
            _ => {}
        }
    }
    for (i, c) in img.iter().enumerate() {
        for k in 0..3 {
            rgba[i * 4 + k] = (c[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    true
}

/// يرسم صورة على النسيج من زاوية العرض الحالية (mvp بترتيب أعمدة OpenGL)، للأوجه المواجهة بس
pub fn project(m: &mut Mesh, rgba: &[u8], w: usize, h: usize, mvp: &[f32; 16], eye: V3, strength: f32) -> usize {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || rgba.len() < w * h * 4 || m.paint.uv.len() != m.tris.len() * 3 {
        return 0;
    }
    if paint::side(&m.paint.texture) == 0 {
        paint::blank_texture(m, [0.8; 3]);
    }
    let res = paint::side(&m.paint.texture);
    let clip = |p: V3| {
        let r = |row: usize| mvp[row] * p[0] + mvp[4 + row] * p[1] + mvp[8 + row] * p[2] + mvp[12 + row];
        (r(0), r(1), r(3))
    };
    // عمق تقريبي حتى الوجه المخفي ورا غيره ما ينصبغ
    const Z: usize = 256;
    let mut depth = vec![f32::MAX; Z * Z];
    let samples = [[0.33f32, 0.33, 0.34], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8], [0.5, 0.5, 0.0], [0.0, 0.5, 0.5], [0.5, 0.0, 0.5]];
    let cell = |x: f32, y: f32| ((((y * 0.5 + 0.5) * Z as f32) as usize).min(Z - 1)) * Z + (((x * 0.5 + 0.5) * Z as f32) as usize).min(Z - 1);
    for t in &m.tris {
        let p = t.map(|v| m.pos[v as usize]);
        for s in samples {
            let q = add(add(mul(p[0], s[0]), mul(p[1], s[1])), mul(p[2], s[2]));
            let (x, y, z) = clip(q);
            if z > 0.0 && (x / z).abs() <= 1.0 && (y / z).abs() <= 1.0 {
                let c = cell(x / z, y / z);
                depth[c] = depth[c].min(dist(q, eye));
            }
        }
    }
    let mut painted = 0;
    for (f, t) in m.tris.iter().enumerate() {
        let p = t.map(|v| m.pos[v as usize]);
        let normal = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        let uv = [0, 1, 2].map(|k| m.paint.uv[f * 3 + k].map(|x| x * res as f32));
        let area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let lo = |i: usize| (uv[0][i].min(uv[1][i]).min(uv[2][i]).floor().max(0.0)) as usize;
        let hi = |i: usize| (uv[0][i].max(uv[1][i]).max(uv[2][i]).ceil() as usize).min(res);
        for y in lo(1)..hi(1) {
            for x in lo(0)..hi(0) {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let edge = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
                let b = [edge(uv[1], uv[2]) / area, edge(uv[2], uv[0]) / area, edge(uv[0], uv[1]) / area];
                if b.iter().any(|&v| v < -0.02) {
                    continue;
                }
                let at = add(add(mul(p[0], b[0]), mul(p[1], b[1])), mul(p[2], b[2]));
                let facing = dot(normal, norm(sub(eye, at)));
                let (cx, cy, cw) = clip(at);
                if facing <= 0.05 || cw <= 0.0 || (cx / cw).abs() > 1.0 || (cy / cw).abs() > 1.0 || dist(at, eye) > depth[cell(cx / cw, cy / cw)] + 0.12 {
                    continue;
                }
                let px = (((cx / cw * 0.5 + 0.5) * w as f32) as usize).min(w - 1);
                let py = (((0.5 - cy / cw * 0.5) * h as f32) as usize).min(h - 1);
                let src = &rgba[(py * w + px) * 4..(py * w + px) * 4 + 4];
                let k = strength.clamp(0.0, 1.0) * src[3] as f32 / 255.0 * (facing * 3.0).min(1.0);
                let dst = &mut m.paint.texture[(y * res + x) * 4..(y * res + x) * 4 + 3];
                for c in 0..3 {
                    dst[c] = (dst[c] as f32 + (src[c] as f32 - dst[c] as f32) * k).round() as u8;
                }
                painted += 1;
            }
        }
    }
    painted
}

/// قطعة UDIM من النسيج: الأطلس مقسوم 2×2 (1001، 1002، 1011، 1012)
pub fn udim_tile(m: &Mesh, tile: usize) -> Option<(usize, Vec<u8>)> {
    let res = paint::side(&m.paint.texture);
    if res == 0 || tile > 3 {
        return None;
    }
    let half = res / 2;
    let (ox, oy) = ((tile % 2) * half, (tile / 2) * half);
    let mut out = Vec::with_capacity(half * half * 4);
    for y in 0..half {
        let at = ((oy + y) * res + ox) * 4;
        out.extend_from_slice(&m.paint.texture[at..at + half * 4]);
    }
    Some((half, out))
}

impl Scene {
    pub(crate) fn graph_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let i = arg(0, 0.0).max(0.0) as usize;
        let color = self.color;
        Some(match name {
            "sh_add" => {
                let nodes = &mut self.object().deform.shader;
                if i >= SHADER_KINDS.len() || nodes.len() >= 24 { return Some(false); }
                let n = nodes.len() as i32;
                nodes.push(ShaderNode { kind: i as u8, a: n - 1, b: if (4..=6).contains(&i) || i == 8 { n - 2 } else { -1 }, color, value: if i == 4 { 0.5 } else { 0.0 } });
                true
            }
            // sh_set(العقدة، 0 مدخل أ | 1 مدخل ب | 2 القيمة | 3 لون الفرشاة، الرقم)
            "sh_set" => {
                let Some(n) = self.object().deform.shader.get_mut(i) else { return Some(false) };
                let v = arg(2, 0.0);
                let link = if v >= 0.0 && (v as usize) < i { v as i32 } else { -1 };
                match arg(1, 0.0) as u32 {
                    0 => n.a = link,
                    1 => n.b = link,
                    2 => n.value = v.clamp(-50.0, 50.0),
                    _ => n.color = color,
                }
                true
            }
            "sh_delete" => {
                let nodes = &mut self.object().deform.shader;
                if i >= nodes.len() { return Some(false); }
                nodes.remove(i);
                for n in nodes.iter_mut() {
                    for link in [&mut n.a, &mut n.b] {
                        if *link == i as i32 { *link = -1; } else if *link > i as i32 { *link -= 1; }
                    }
                }
                true
            }
            "shader_apply" => {
                let o = self.object();
                let nodes = o.deform.shader.clone();
                if nodes.is_empty() { return Some(false); }
                let attr = o.deform.attrs.get(i).filter(|x| x.data.len() == o.mesh.pos.len()).map(|x| x.data.clone());
                self.change("عقد الخامة", |m| {
                    m.paint.colors = (0..m.pos.len()).map(|v| shade(&nodes, m.pos[v], m.nor[v], attr.as_ref().map_or(0.0, |x| x[v]))).collect();
                    for mat in &mut m.paint.materials {
                        (mat.color, mat.mix_factor, mat.extra[3]) = ([1.0; 3], 0.0, 0.0);
                    }
                    if m.paint.materials.is_empty() {
                        m.paint.materials.push(paint::Material { color: [1.0; 3], ..Default::default() });
                    }
                });
                true
            }
            "sim_zone" => {
                let floor = self.world.floor;
                let end = self.stage.end.clamp(1, 240);
                let o = self.object();
                o.cache = simulate(&o.mesh, i.min(4) as u8, arg(1, 0.5), end, floor);
                true
            }
            "sim_zone_apply" => {
                let f = self.stage.frame as usize;
                let o = &self.objects[self.active];
                let Some(state) = o.cache.get(f).or(o.cache.last()).filter(|c| c.len() == o.mesh.pos.len()).cloned() else { return Some(false) };
                self.object().cache.clear();
                self.change("ثبّت المحاكاة", |m| { m.pos = state; m.rebuild(); });
                true
            }
            // texture_res(الضلع): 256، 512، 1024، 2048
            "texture_res" => {
                let to = i;
                if ![256, 512, 1024, 2048].contains(&to) { return Some(false); }
                let o = self.object();
                if paint::side(&o.mesh.paint.texture) == 0 {
                    paint::blank_texture(&mut o.mesh, [0.8; 3]);
                }
                let from = paint::side(&o.mesh.paint.texture);
                o.mesh.paint.texture = paint::resize(&o.mesh.paint.texture, from, from, to, false);
                o.version += 1;
                true
            }
            // map_make(0 خشونة | 1 معدنية | 2 عمودي، القوة): من سطوع صورة النسيج
            "map_make" => {
                let o = self.object();
                if i > 2 || paint::side(&o.mesh.paint.texture) == 0 { return Some(false); }
                o.mesh.paint.maps[i] = if i == 2 { paint::normal_from_height(&o.mesh.paint.texture, arg(1, 2.0).clamp(-20.0, 20.0)) } else { o.mesh.paint.texture.clone() };
                o.version += 1;
                true
            }
            "map_clear" => {
                let o = self.object();
                o.mesh.paint.maps = Default::default();
                o.version += 1;
                true
            }
            "translucency" => {
                let o = self.object();
                o.deform.translucency = arg(0, 0.0).clamp(0.0, 1.0);
                o.version += 1;
                true
            }
            // instance_add(العدد، المسافة، دوران عشوائي، فرق الحجم): نسخ خفيفة منثورة
            "instance_add" => {
                let spread = arg(1, 1.5).clamp(0.05, 50.0);
                let (turn, vary) = (arg(2, 1.0).clamp(0.0, 1.0), arg(3, 0.2).clamp(0.0, 0.9));
                let o = self.object();
                let room = 63usize.saturating_sub(o.deform.instances.len());
                if room == 0 { return Some(false); }
                for _ in 0..i.clamp(1, room) {
                    let n = o.deform.instances.len() as u32 + 1;
                    // دوامة ذهبية حتى ما تتراكب
                    let (angle, radius) = (n as f32 * 2.39996, spread * (n as f32).sqrt());
                    let r = |k: u32| crate::physics::rand(n * 7 + k);
                    o.deform.instances.push([angle.cos() * radius, 0.0, angle.sin() * radius, (r(1) - 0.5) * 6.283 * turn, 1.0 + (r(2) - 0.5) * vary * 2.0]);
                }
                true
            }
            "instance_clear" => { self.object().deform.instances.clear(); true }
            // instance_realize: تحويل النسخ لمجسمات حقيقية
            "instance_realize" => {
                let o = &self.objects[self.active];
                let (list, mesh, name) = (o.deform.instances.clone(), o.mesh.clone(), o.name.clone());
                if list.is_empty() { return Some(false); }
                let source = self.active;
                self.object().deform.instances.clear();
                for t in list.into_iter().take(256usize.saturating_sub(self.objects.len())) {
                    let mut m = mesh.clone();
                    let (sin, cos) = t[3].sin_cos();
                    for p in &mut m.pos {
                        let q = mul(*p, t[4]);
                        *p = [q[0] * cos + q[2] * sin + t[0], q[1] + t[1], -q[0] * sin + q[2] * cos + t[2]];
                    }
                    m.rebuild();
                    self.add(&name, m);
                }
                self.active = source;
                true
            }
            // comp_add(النوع، القوة) — سلسلة تنطبق على التصيير
            "comp_add" => {
                let chain = &mut self.world.meta.comp;
                if i > 9 || chain.len() >= 16 { return Some(false); }
                chain.push((i as u8, arg(1, 0.5).clamp(-3.0, 3.0)));
                true
            }
            "comp_delete" => {
                let chain = &mut self.world.meta.comp;
                if i >= chain.len() { return Some(false); }
                chain.remove(i);
                true
            }
            _ => return None,
        })
    }

    /// مكتبة مربوطة: يستورد ملف أصل ويتذكر مصدره، وإذا المصدر موجود يحدّث مجسمه
    pub fn link_asset(&mut self, source: &str, data: &[u8]) -> Result<(), String> {
        let lib = Scene::load(data)?;
        let first = lib.objects.into_iter().next().ok_or("الملف فارغ")?;
        let mut updated = false;
        for o in self.objects.iter_mut().filter(|o| o.deform.source == source) {
            o.history.whole("تحديث الأصل", &o.mesh);
            o.mesh = first.mesh.clone();
            o.version += 1;
            updated = true;
        }
        if !updated {
            self.add(&first.name, first.mesh);
            self.object().deform.source = source.to_string();
        }
        Ok(())
    }
}
