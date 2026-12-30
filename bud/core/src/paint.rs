//! الخامات، تلوين الرؤوس، تلوين الصورة (النسيج)، درزات وفرد UV.
use crate::brush::{falloff, Falloff};
use crate::math::*;
use crate::mesh::Mesh;
use std::collections::{HashMap, HashSet};

pub const TEX: usize = 512;
pub const SLOTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Material {
    pub color: V3,
    pub emission: V3,
    pub glow: f32,
    /// 0 = إضاءة ناعمة، 2..6 = درجات كرتونية
    pub toon: f32,
    /// تدرج لوني حسب الإضاءة: ظل، وسط، ضوء
    pub ramp_on: bool,
    pub ramp: [V3; 3],
    pub ramp_mid: f32,
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    pub mix: V3,
    pub mix_factor: f32,
}

impl Default for Material {
    fn default() -> Material {
        Material {
            color: [0.8, 0.8, 0.8], emission: [1.0, 0.6, 0.2], glow: 0.0, toon: 0.0, ramp_on: false,
            ramp: [[0.15, 0.1, 0.3], [0.7, 0.35, 0.3], [1.0, 0.9, 0.7]], ramp_mid: 0.5,
            hue: 0.0, sat: 1.0, val: 1.0, mix: [1.0, 0.0, 0.0], mix_factor: 0.0,
        }
    }
}

fn to_hsv(c: V3) -> V3 {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let d = hi - lo;
    let h = if d <= 0.0 { 0.0 } else if hi == c[0] { ((c[1] - c[2]) / d).rem_euclid(6.0) } else if hi == c[1] { (c[2] - c[0]) / d + 2.0 } else { (c[0] - c[1]) / d + 4.0 };
    [h / 6.0, if hi <= 0.0 { 0.0 } else { d / hi }, hi]
}

fn from_hsv(c: V3) -> V3 {
    let h = c[0].rem_euclid(1.0) * 6.0;
    let k = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        c[2] - c[2] * c[1] * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    [k(5.0), k(3.0), k(1.0)]
}

impl Material {
    /// اللون النهائي بعد المزج وضبط الصبغة والإشباع والإضاءة
    pub fn surface(&self, base: V3) -> V3 {
        let c = lerp(base, self.mix, self.mix_factor.clamp(0.0, 1.0));
        let h = to_hsv(c);
        from_hsv([h[0] + self.hue, (h[1] * self.sat).clamp(0.0, 1.0), (h[2] * self.val).clamp(0.0, 1.0)])
    }

    pub const FLOATS: usize = 26;

    pub fn pack(&self) -> [f32; Material::FLOATS] {
        let mut o = [0.0; Material::FLOATS];
        let v3 = [self.color, self.emission, self.ramp[0], self.ramp[1], self.ramp[2], self.mix];
        for (i, v) in v3.iter().enumerate() {
            o[i * 3..i * 3 + 3].copy_from_slice(v);
        }
        o[18..].copy_from_slice(&[self.glow, self.toon, self.ramp_on as u8 as f32, self.ramp_mid, self.hue, self.sat, self.val, self.mix_factor]);
        o
    }

    pub fn unpack(a: &[f32]) -> Material {
        let v = |i: usize| [a[i * 3], a[i * 3 + 1], a[i * 3 + 2]];
        Material {
            color: v(0), emission: v(1), ramp: [v(2), v(3), v(4)], mix: v(5), glow: a[18], toon: a[19], ramp_on: a[20] > 0.5,
            ramp_mid: a[21], hue: a[22], sat: a[23], val: a[24], mix_factor: a[25],
        }
    }

    /// خاصية برقم (ترتيب pack)، حتى الواجهة تعدلها
    pub fn set(&mut self, i: usize, v: f32) -> bool {
        let mut a = self.pack();
        let Some(x) = a.get_mut(i) else { return false };
        *x = v;
        *self = Material::unpack(&a);
        true
    }
}

/// بيانات التلوين المرافقة للشبكة (تنحفظ وياها بالتراجع)
#[derive(Clone, Default)]
pub struct Paint {
    /// لون لكل رأس، فارغ = أبيض
    pub colors: Vec<V3>,
    /// إحداثيات UV لكل زاوية مثلث، فارغ = ما انفردت
    pub uv: Vec<[f32; 2]>,
    pub seams: HashSet<(u32, u32)>,
    /// خانة الخامة لكل مثلث
    pub slot: Vec<u8>,
    pub materials: Vec<Material>,
    /// صورة TEX×TEX بصيغة RGBA، فارغ = بدون
    pub texture: Vec<u8>,
}

impl Paint {
    pub fn material(&self, slot: u8) -> Material {
        self.materials.get(slot as usize).copied().unwrap_or_default()
    }
    pub fn color(&self, v: usize) -> V3 {
        self.colors.get(v).copied().unwrap_or([1.0; 3])
    }
    /// إذا تغير عدد الرؤوس أو المثلثات (نحت ديناميكي، إعادة بناء) نعدل الأحجام
    pub fn fit(&mut self, verts: usize, tris: usize) {
        if !self.colors.is_empty() {
            self.colors.resize(verts, [1.0; 3]);
        }
        if !self.slot.is_empty() {
            self.slot.resize(tris, 0);
        }
        if self.uv.len() != tris * 3 {
            self.uv.clear();
        }
    }
    pub fn bytes(&self) -> usize {
        self.colors.len() * 12 + self.uv.len() * 8 + self.slot.len() + self.texture.len()
    }
}

/// يلون الرؤوس داخل كرة الفرشاة
pub fn vertex_dab(m: &mut Mesh, c: V3, radius: f32, strength: f32, kind: Falloff, color: V3) -> Vec<u32> {
    let mut near = Vec::new();
    m.within(c, radius, &mut near);
    if m.paint.colors.is_empty() {
        m.paint.colors = vec![[1.0; 3]; m.pos.len()];
    }
    for &v in &near {
        let i = v as usize;
        let w = falloff(kind, dist(m.pos[i], c) / radius) * strength * (1.0 - m.mask[i]);
        m.paint.colors[i] = lerp(m.paint.colors[i], color, w.clamp(0.0, 1.0));
    }
    near
}

/// يعبي اللون على الأوجه المحددة أو الكل
pub fn fill_color(m: &mut Mesh, faces: &[usize], color: V3) {
    if m.paint.colors.is_empty() {
        m.paint.colors = vec![[1.0; 3]; m.pos.len()];
    }
    let verts: Vec<usize> = if faces.is_empty() {
        (0..m.pos.len()).collect()
    } else {
        faces.iter().filter_map(|&f| m.tris.get(f)).flatten().map(|&v| v as usize).collect()
    };
    for v in verts {
        if m.mask[v] < 0.5 {
            m.paint.colors[v] = color;
        }
    }
}

fn island_project(m: &Mesh, faces: &[usize]) -> (Vec<[f32; 2]>, [f32; 2]) {
    let mut n = [0.0; 3];
    for &f in faces {
        n = add(n, m.face_cross(f));
    }
    let n = norm(n);
    let side = if n[1].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let t = norm(cross(side, n));
    let b = cross(n, t);
    let mut uv: Vec<[f32; 2]> = faces.iter().flat_map(|&f| m.tris[f]).map(|v| {
        let p = m.pos[v as usize];
        [dot(p, t), dot(p, b)]
    }).collect();
    let mut lo = [f32::MAX; 2];
    let mut hi = [f32::MIN; 2];
    for p in &uv {
        for i in 0..2 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    for p in &mut uv {
        *p = [p[0] - lo[0], p[1] - lo[1]];
    }
    (uv, [hi[0] - lo[0], hi[1] - lo[1]])
}

/// فرد UV: جزر يفصلها الدرز (إذا use_seams) وزاوية السطح، وبعدين ترتيبها بالمربع. يرجع عدد الجزر
pub fn unwrap(m: &mut Mesh, use_seams: bool, angle: f32) -> usize {
    let mut edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (f, t) in m.tris.iter().enumerate() {
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push(f);
        }
    }
    let normals: Vec<V3> = (0..m.tris.len()).map(|f| norm(m.face_cross(f))).collect();
    let limit = angle.cos();
    let mut seen = vec![false; m.tris.len()];
    let mut islands: Vec<Vec<usize>> = Vec::new();
    for start in 0..m.tris.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut list = vec![start];
        let mut at = 0;
        while at < list.len() {
            let f = list[at];
            at += 1;
            for i in 0..3 {
                let (a, b) = (m.tris[f][i], m.tris[f][(i + 1) % 3]);
                let e = (a.min(b), a.max(b));
                if use_seams && m.paint.seams.contains(&e) {
                    continue;
                }
                for &g in &edges[&e] {
                    if !seen[g] && dot(normals[g], normals[start]) >= limit {
                        seen[g] = true;
                        list.push(g);
                    }
                }
            }
        }
        islands.push(list);
    }
    let projected: Vec<_> = islands.iter().map(|f| island_project(m, f)).collect();
    // رفوف: الأطول أولاً، ونصغر المقياس لحد ما الكل يدخل
    let mut order: Vec<usize> = (0..islands.len()).collect();
    order.sort_by(|&a, &b| projected[b].1[1].total_cmp(&projected[a].1[1]));
    let area: f32 = projected.iter().map(|p| p.1[0] * p.1[1]).sum();
    let widest = projected.iter().map(|p| p.1[0].max(p.1[1])).fold(1e-6, f32::max);
    let pad = 2.0 / TEX as f32;
    let mut scale = (1.0 / area.max(1e-9).sqrt()).min(1.0 / widest) * 1.1;
    let mut place = vec![[0.0f32; 2]; islands.len()];
    for _ in 0..200 {
        let (mut x, mut y, mut row) = (pad, pad, 0.0f32);
        let mut fits = true;
        for &i in &order {
            let [w, h] = [projected[i].1[0] * scale, projected[i].1[1] * scale];
            if x + w + pad > 1.0 {
                x = pad;
                y += row + pad;
                row = 0.0;
            }
            if x + w + pad > 1.0 || y + h + pad > 1.0 {
                fits = false;
                break;
            }
            place[i] = [x, y];
            x += w + pad;
            row = row.max(h);
        }
        if fits {
            break;
        }
        scale *= 0.93;
    }
    m.paint.uv = vec![[0.0; 2]; m.tris.len() * 3];
    for (i, faces) in islands.iter().enumerate() {
        for (k, &f) in faces.iter().enumerate() {
            for c in 0..3 {
                let p = projected[i].0[k * 3 + c];
                m.paint.uv[f * 3 + c] = [place[i][0] + p[0] * scale, place[i][1] + p[1] * scale];
            }
        }
    }
    islands.len()
}

pub fn blank_texture(m: &mut Mesh, color: V3) {
    let px = [(color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8, 255];
    m.paint.texture = px.repeat(TEX * TEX);
}

/// صورة خارجية بأي حجم تنقص لحجم النسيج
pub fn set_texture(m: &mut Mesh, rgba: &[u8], w: usize, h: usize) -> bool {
    if w == 0 || h == 0 || w > 8192 || h > 8192 || rgba.len() < w * h * 4 {
        return false;
    }
    let mut t = vec![0; TEX * TEX * 4];
    for y in 0..TEX {
        for x in 0..TEX {
            // v=0 جوه، والصورة أول سطرها فوق
            let from = ((h - 1 - y * h / TEX) * w + x * w / TEX) * 4;
            t[(y * TEX + x) * 4..(y * TEX + x) * 4 + 4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    m.paint.texture = t;
    true
}

/// تلوين على الصورة: كل نقطة نسيج مكانها ثلاثي الأبعاد داخل الفرشاة تنلون. يرجع عدد النقاط
pub fn texture_dab(m: &mut Mesh, c: V3, radius: f32, strength: f32, kind: Falloff, color: V3) -> usize {
    if m.paint.uv.len() != m.tris.len() * 3 || m.paint.texture.len() != TEX * TEX * 4 {
        return 0;
    }
    let mut painted = 0;
    let rgb = color.map(|c| c.clamp(0.0, 1.0) * 255.0);
    for (f, t) in m.tris.iter().enumerate() {
        let p = t.map(|v| m.pos[v as usize]);
        if (0..3).any(|i| p[0][i].min(p[1][i]).min(p[2][i]) > c[i] + radius || p[0][i].max(p[1][i]).max(p[2][i]) < c[i] - radius) {
            continue;
        }
        let uv = [0, 1, 2].map(|k| m.paint.uv[f * 3 + k].map(|x| x * TEX as f32));
        let area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[2][0] - uv[0][0]) * (uv[1][1] - uv[0][1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let lo = |i: usize| (uv[0][i].min(uv[1][i]).min(uv[2][i]).floor().max(0.0)) as usize;
        let hi = |i: usize| (uv[0][i].max(uv[1][i]).max(uv[2][i]).ceil() as usize).min(TEX);
        for y in lo(1)..hi(1) {
            for x in lo(0)..hi(0) {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let edge = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
                let w = [edge(uv[1], uv[2]) / area, edge(uv[2], uv[0]) / area, edge(uv[0], uv[1]) / area];
                if w.iter().any(|&w| w < -0.02) {
                    continue;
                }
                let at = add(add(mul(p[0], w[0]), mul(p[1], w[1])), mul(p[2], w[2]));
                let d = dist(at, c) / radius;
                if d >= 1.0 {
                    continue;
                }
                let mask: f32 = (0..3).map(|k| m.mask[t[k] as usize] * w[k]).sum();
                let k = (falloff(kind, d) * strength * (1.0 - mask)).clamp(0.0, 1.0);
                let px = &mut m.paint.texture[(y * TEX + x) * 4..(y * TEX + x) * 4 + 3];
                for i in 0..3 {
                    px[i] = (px[i] as f32 + (rgb[i] - px[i] as f32) * k).round() as u8;
                }
                painted += 1;
            }
        }
    }
    painted
}

/// بيانات عرض الخامات: [عدد الدفعات، لكل دفعة: عدد الرؤوس + 26 رقم خامة، ثم الرؤوس (موقع، عمودي، لون، uv)]
pub fn preview(m: &Mesh, posed: Option<&(Vec<V3>, Vec<V3>)>) -> Vec<f32> {
    let (pos, nor) = posed.filter(|p| p.0.len() == m.pos.len()).map_or((&m.pos, &m.nor), |p| (&p.0, &p.1));
    let slot = |f: usize| m.paint.slot.get(f).copied().unwrap_or(0);
    let mut order: Vec<usize> = (0..m.tris.len()).collect();
    order.sort_by_key(|&f| slot(f));
    let mut groups: Vec<(u8, usize)> = Vec::new();
    for &f in &order {
        match groups.last_mut() {
            Some(g) if g.0 == slot(f) => g.1 += 3,
            _ => groups.push((slot(f), 3)),
        }
    }
    let mut out = vec![groups.len() as f32];
    for g in &groups {
        let mat = m.paint.material(g.0);
        out.push(g.1 as f32);
        let mut packed = mat.pack();
        packed[..3].copy_from_slice(&mat.surface(mat.color));
        out.extend(packed);
    }
    for &f in &order {
        for c in 0..3 {
            let v = m.tris[f][c] as usize;
            out.extend(pos[v]);
            out.extend(nor[v]);
            out.extend(m.paint.color(v));
            out.extend(m.paint.uv.get(f * 3 + c).copied().unwrap_or([0.0; 2]));
        }
    }
    out
}
