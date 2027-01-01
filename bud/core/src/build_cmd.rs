//! أوامر البناء وأدوات الشبكة الجديدة (تنربط بأوامر المشهد).
use crate::curve::Curve;
use crate::gen;
use crate::math::*;
use crate::mesh::Mesh;
use crate::scene::Scene;
use crate::tools;

impl Scene {
    /// يضيف مجسم جديد بمكان المؤشر
    fn place_new(&mut self, name: &str, mut m: Mesh) -> bool {
        if m.tris.is_empty() {
            return false;
        }
        let c = self.cursor;
        for p in &mut m.pos {
            *p = add(*p, c);
        }
        m.rebuild();
        self.add(name, m);
        true
    }

    /// يحط أجزاء القالب بأضوائه؛ الكرة الأولية تنخفي والكاميرا تحتضنه
    fn place_template<S: AsRef<str>>(&mut self, parts: Vec<(S, crate::mesh::Mesh)>) {
        let fresh = self.objects.len() == 1 && self.objects[0].version == 1;
        if fresh {
            self.objects[0].visible = false;
        }
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (name, m) in parts {
            let (a, b) = m.bounds();
            lo = [0, 1, 2].map(|i| lo[i].min(a[i]));
            hi = [0, 1, 2].map(|i| hi[i].max(b[i]));
            self.place_new(name.as_ref(), m);
        }
        if fresh {
            let mid = add(self.cursor, mul(add(lo, hi), 0.5));
            let cam = self.stage.cam();
            cam.target = mid;
            let radius = len(sub(hi, lo)) * 0.5;
            cam.eye = add(mid, mul(norm([0.55, 0.38, 1.0]), radius * 4.1));
        }
        if self.stage.lights.len() < 3 {
            let mut warm = crate::cinema::Light::new(1);
            (warm.pos, warm.color, warm.power) = ([2.6, 3.0, 2.4], [1.0, 0.78, 0.52], 3.0);
            let mut cool = crate::cinema::Light::new(1);
            (cool.pos, cool.color, cool.power, cool.shadow) = ([-2.8, 2.2, 1.6], [0.50, 0.68, 1.0], 2.0, false);
            self.stage.lights.push(warm);
            self.stage.lights.push(cool);
        }
    }

    /// قالب من ملف ‎.budt: أجزاء ملونة جاهزة
    pub(crate) fn import_template(&mut self, data: &[u8]) -> Result<(), String> {
        let bad = || "ملف القالب تالف".to_string();
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = at.checked_add(n).ok_or_else(bad)?;
            let out = data.get(at..end).ok_or_else(bad)?;
            at = end;
            Ok(out)
        };
        if take(4)? != b"BUDT" {
            return Err(bad());
        }
        let word = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let count = word(take(4)?).min(64);
        let mut parts = Vec::new();
        for _ in 0..count {
            let n = word(take(4)?) as usize;
            let name = String::from_utf8_lossy(take(n.min(200))?).into_owned();
            let (nv, nt) = (word(take(4)?) as usize, word(take(4)?) as usize);
            if nv > 500_000 || nt > 1_000_000 {
                return Err(bad());
            }
            let mut vecs = |k: usize| -> Result<Vec<[u8; 12]>, String> { Ok(take(k * 12)?.chunks_exact(12).map(|c| c.try_into().unwrap()).collect()) };
            let floats = |c: &[u8; 12]| [0, 4, 8].map(|o| f32::from_bits(word(&c[o..o + 4])));
            let pos: Vec<[f32; 3]> = vecs(nv)?.iter().map(floats).collect();
            let col: Vec<[f32; 3]> = vecs(nv)?.iter().map(floats).collect();
            let tris: Vec<[u32; 3]> = vecs(nt)?.iter().map(|c| [0, 4, 8].map(|o| word(&c[o..o + 4]))).collect();
            if pos.iter().flatten().any(|v| !v.is_finite()) || tris.iter().flatten().any(|&i| i as usize >= nv) {
                return Err(bad());
            }
            let mut m = crate::mesh::Mesh::new(pos, tris);
            m.paint.colors = col;
            parts.push((name, m));
        }
        if parts.is_empty() {
            return Err(bad());
        }
        self.place_template(parts);
        Ok(())
    }

    pub(crate) fn build_command(&mut self, name: &str, a: &[f32]) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let sel = self.selected.clone();
        let picked = self.picked.clone();
        Some(match name {
            "gen_plane" => self.place_new("سطح", gen::plane(arg(0, 2.0).clamp(0.1, 100.0), arg(1, 20.0) as usize)),
            "gen_cylinder" => self.place_new("أسطوانة", gen::cylinder(0.5, 1.2, arg(0, 40.0) as usize)),
            "gen_cone" => self.place_new("مخروط", gen::cone(0.6, 1.2, arg(0, 40.0) as usize)),
            "gen_torus" => self.place_new("حلقة", gen::torus(0.6, 0.2, arg(0, 48.0) as usize)),
            "gen_wall" => {
                let (l, h, t) = (arg(0, 3.0).clamp(0.1, 100.0), arg(1, 1.6).clamp(0.1, 20.0), arg(2, 0.15).clamp(0.01, 2.0));
                let mut b = gen::Build::default();
                gen::wall(&mut b, [-l / 2.0, 0.0], [l / 2.0, 0.0], h, t, &[], [0.86, 0.80, 0.70]);
                self.place_new("جدار", b.mesh())
            }
            "gen_door" => self.place_new("باب", gen::door(arg(0, 0.8).clamp(0.2, 10.0), arg(1, 1.4).clamp(0.3, 20.0), 0.14)),
            "gen_window" => {
                let m = gen::window(arg(0, 0.9).clamp(0.2, 10.0), arg(1, 0.8).clamp(0.2, 10.0), 0.12, arg(2, 2.0) as usize, arg(3, 2.0) as usize);
                self.place_new("شباك", m)
            }
            "gen_stairs" => {
                let m = gen::stairs(arg(0, 10.0) as usize, arg(1, 1.0).clamp(0.2, 10.0), 0.16, 0.24, arg(2, 1.0) > 0.5);
                self.place_new("درج", m)
            }
            "gen_roof" => self.place_new("سقف", gen::roof(arg(0, 3.0).clamp(0.3, 100.0), arg(1, 2.4).clamp(0.3, 100.0), arg(2, 1.0).clamp(0.05, 20.0), arg(3, 0.0) as u32)),
            "gen_room" => self.place_new("غرفة", gen::room(arg(0, 3.0).clamp(1.0, 50.0), arg(1, 2.6).clamp(1.0, 50.0), arg(2, 1.6).clamp(0.5, 20.0), 0.12)),
            "gen_walls_path" => {
                let Some(curve) = self.objects[self.active].mesh.curve.clone() else { return Some(false) };
                let points = sample(&curve);
                let m = gen::walls_along(&points, curve.cyclic, arg(0, 1.4).clamp(0.1, 20.0), arg(1, 0.12).clamp(0.01, 2.0));
                if m.tris.is_empty() {
                    return Some(false);
                }
                self.add("جدران المخطط", m);
                true
            }
            "gen_city" => self.place_new("مدينة", gen::city(arg(0, 3.0) as usize, arg(1, 1.0) as u32)),
            "gen_terrain" => self.place_new("تضاريس", gen::terrain(arg(0, 8.0).clamp(1.0, 200.0), arg(1, 90.0) as usize, arg(2, 1.6).clamp(0.0, 50.0), arg(3, 1.0) as u32)),
            "gen_tree" => self.place_new("شجرة", gen::tree(arg(0, 4.0) as u32, arg(1, 1.0), arg(2, 1.0) as u32)),
            "gen_rock" => self.place_new("صخرة", gen::rock(arg(0, 1.0) as u32)),
            "gen_asset" => {
                let k = arg(0, 0.0) as usize;
                if k >= gen::ASSETS.len() {
                    return Some(false);
                }
                self.place_new(gen::ASSETS[k], gen::asset(k))
            }
            "template" => {
                // مجسمات ملونة جاهزة بأضوائها؛ الكرة الأولية تنخفي حتى ما تغطي القالب
                let parts = crate::templates::build(arg(0, 0.0) as usize);
                if parts.is_empty() {
                    return Some(false);
                }
                self.place_template(parts);
                true
            }
            "gen_scatter" => {
                // ينثر المجسم النشط فوق المجسم المختار
                let g = arg(0, -1.0) as usize;
                if g >= self.objects.len() || g == self.active {
                    return Some(false);
                }
                let m = gen::scatter(&self.objects[self.active].mesh, &self.objects[g].mesh, arg(1, 40.0) as usize, arg(2, 1.0) as u32, arg(3, 0.3));
                let Some(m) = m else { return Some(false) };
                self.add("منثور", m);
                true
            }
            "flip_normals" => {
                self.change("قلب العموديات", |m| tools::flip(m, &sel));
                true
            }
            "recalc_normals" => {
                self.change("تصحيح العموديات", |m| {
                    tools::recalculate(m);
                });
                true
            }
            "bridge" => {
                // نشيل الأوجه المحددة (منطقتين) ونوصل الحلقتين
                let mut m = self.objects[self.active].mesh.clone();
                if !sel.is_empty() && !crate::extra::delete_faces(&mut m, &sel) {
                    return Some(false);
                }
                let loops = tools::boundary_loops(&m);
                if loops.len() != 2 {
                    return Some(false);
                }
                tools::bridge(&mut m, &loops[0], &loops[1]);
                self.change("جسر الحلقات", |o| *o = m);
                self.selected.clear();
                self.picked.clear();
                true
            }
            "merge_picked" => {
                let mut m = self.objects[self.active].mesh.clone();
                if !tools::merge_verts(&mut m, &picked) {
                    return Some(false);
                }
                self.change("دمج الرؤوس", |o| *o = m);
                self.picked.clear();
                true
            }
            "dissolve" => {
                let mut verts = picked.clone();
                if verts.is_empty() {
                    verts = self.picked_verts();
                }
                let mut m = self.objects[self.active].mesh.clone();
                if verts.is_empty() || !tools::dissolve(&mut m, &verts) {
                    return Some(false);
                }
                self.change("إذابة", |o| *o = m);
                self.picked.clear();
                self.selected.clear();
                true
            }
            "slide" => {
                let verts = self.picked_verts();
                let mut m = self.objects[self.active].mesh.clone();
                if !tools::slide(&mut m, &verts, arg(0, 0.3).clamp(-1.0, 1.0)) {
                    return Some(false);
                }
                self.change("انزلاق الحافة", |o| *o = m);
                true
            }
            "knife" => {
                if picked.len() < 2 {
                    return Some(false);
                }
                let (u, v) = (picked[picked.len() - 2] as usize, picked[picked.len() - 1] as usize);
                let mut m = self.objects[self.active].mesh.clone();
                if u >= m.pos.len() || v >= m.pos.len() {
                    return Some(false);
                }
                let n = norm(add(m.nor[u], m.nor[v]));
                let (p, q) = (m.pos[u], m.pos[v]);
                if tools::knife(&mut m, p, q, n) == 0 {
                    return Some(false);
                }
                self.change("سكين", |o| *o = m);
                true
            }
            "hide_sel" => {
                if sel.is_empty() {
                    return Some(false);
                }
                let Some((rest, part)) = crate::extra::separate(&self.objects[self.active].mesh, &sel) else { return Some(false) };
                let keep = self.active;
                let hidden = format!("{HIDDEN}{}", self.objects[keep].name);
                self.change("إخفاء الأوجه", |m| *m = rest);
                self.add(&hidden, part);
                self.object().visible = false;
                self.active = keep;
                self.selected.clear();
                self.picked.clear();
                true
            }
            "reveal_all" => {
                let keep = self.active;
                let tag = format!("{HIDDEN}{}", self.objects[keep].name);
                let parts: Vec<usize> = (0..self.objects.len()).filter(|&i| self.objects[i].name.starts_with(&tag)).collect();
                if parts.is_empty() {
                    return Some(false);
                }
                let mut m = self.objects[keep].mesh.clone();
                for &i in &parts {
                    join(&mut m, &self.objects[i].mesh);
                }
                self.change("إظهار الأوجه", |o| *o = m);
                let id = self.objects[keep].id;
                for &i in parts.iter().rev() {
                    self.objects.remove(i);
                }
                self.active = self.objects.iter().position(|o| o.id == id).unwrap_or(0);
                true
            }
            "shrinkwrap" => {
                let g = arg(0, -1.0) as usize;
                if g >= self.objects.len() || g == self.active {
                    return Some(false);
                }
                let target = self.objects[g].mesh.clone();
                let offset = arg(1, 0.02);
                self.change("لف على السطح", |m| tools::shrinkwrap(m, &target, offset));
                true
            }
            "lattice" => {
                let point = [arg(0, 1.0) as usize, arg(1, 2.0) as usize, arg(2, 1.0) as usize];
                let delta = [arg(3, 0.0), arg(4, 0.0), arg(5, 0.0)];
                self.change("قفص", |m| tools::lattice(m, point, delta));
                true
            }
            "dimensions" => {
                // أبعاد دقيقة: صفر يعني المحور ما يتغير
                let (lo, hi) = self.objects[self.active].mesh.bounds();
                let c = mul(add(lo, hi), 0.5);
                let k = [0, 1, 2].map(|i| {
                    let want = arg(i, 0.0);
                    if want > 0.0 && hi[i] - lo[i] > 1e-6 { want / (hi[i] - lo[i]) } else { 1.0 }
                });
                self.change("أبعاد دقيقة", |m| {
                    for p in &mut m.pos {
                        *p = [0, 1, 2].map(|i| c[i] + (p[i] - c[i]) * k[i]);
                    }
                    m.rebuild();
                });
                true
            }
            "cursor_set" => {
                self.cursor = [arg(0, 0.0), arg(1, 0.0), arg(2, 0.0)];
                true
            }
            "cursor_to_picked" => {
                let verts = self.picked_verts();
                if verts.is_empty() {
                    return Some(false);
                }
                let m = &self.objects[self.active].mesh;
                let sum = verts.iter().fold([0.0; 3], |s, &v| add(s, m.pos[v as usize]));
                self.cursor = mul(sum, 1.0 / verts.len() as f32);
                true
            }
            "cursor_to_object" => {
                let (lo, hi) = self.objects[self.active].mesh.bounds();
                self.cursor = mul(add(lo, hi), 0.5);
                true
            }
            "to_cursor" => {
                let (lo, hi) = self.objects[self.active].mesh.bounds();
                let d = sub(self.cursor, mul(add(lo, hi), 0.5));
                self.change("للمؤشر", |m| crate::extra::transform(m, d, 0, 0.0, [1.0; 3]));
                true
            }
            "rotate_cursor" | "scale_cursor" => {
                let c = self.cursor;
                let turn = name == "rotate_cursor";
                let axis = (arg(0, 1.0) as usize).min(2);
                let k = if turn { arg(1, 0.26) } else { arg(0, 1.1).clamp(0.05, 20.0) };
                self.change("حول المؤشر", |m| {
                    for p in &mut m.pos {
                        *p = sub(*p, c);
                    }
                    if turn {
                        crate::extra::transform_origin(m, axis, k);
                    } else {
                        for p in &mut m.pos {
                            *p = mul(*p, k);
                        }
                    }
                    for p in &mut m.pos {
                        *p = add(*p, c);
                    }
                    m.rebuild();
                });
                true
            }
            _ => return None,
        })
    }
}

pub const HIDDEN: &str = "مخفي من ";

/// يدمج شبكة ثانية ويلحم الرؤوس المتطابقة
pub fn join(m: &mut Mesh, other: &Mesh) {
    // الألوان الفارغة تعني أبيض
    let colored = !m.paint.colors.is_empty() || !other.paint.colors.is_empty();
    if colored {
        m.paint.colors.resize(m.pos.len(), [1.0; 3]);
    }
    let mut at = std::collections::HashMap::new();
    let key = |p: V3| p.map(|c| (c * 100_000.0).round() as i64);
    for (i, &p) in m.pos.iter().enumerate() {
        at.insert(key(p), i as u32);
    }
    let map: Vec<u32> = other.pos.iter().enumerate().map(|(i, &p)| {
        *at.entry(key(p)).or_insert_with(|| {
            m.pos.push(p);
            m.mask.push(other.mask.get(i).copied().unwrap_or(0.0));
            if colored {
                m.paint.colors.push(other.paint.colors.get(i).copied().unwrap_or([1.0; 3]));
            }
            m.pos.len() as u32 - 1
        })
    }).collect();
    for (f, t) in other.tris.iter().enumerate() {
        m.tris.push(t.map(|v| map[v as usize]));
        m.face_set.push(other.face_set.get(f).copied().unwrap_or(0));
    }
    m.rebuild();
}

/// نقاط المنحني بعد التنعيم (كل قطعة مستقيمة تبقى نقطتين)
fn sample(c: &Curve) -> Vec<V3> {
    c.points.iter().map(|p| p.co).collect()
}
