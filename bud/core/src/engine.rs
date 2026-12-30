//! جلسة اللمس: تحول الأشعة لضربات بمسافات منتظمة، وتسجلها للتراجع.
use crate::brush::{Brush, Settings, Stroke, BRUSHES};
use crate::math::*;
use crate::mesh::Mesh;
use crate::scene::Scene;
use crate::{edit, ops};

pub struct Engine {
    pub scene: Scene,
    pub settings: Settings,
    /// حجم التفاصيل الديناميكية، صفر = طافي
    pub detail: f32,
    live: Option<Live>,
    /// الضغط يغير الحجم، الضغط يغير القوة، الميل يغير القوة
    pen: [bool; 3],
    /// نعرض أوزان المجموعة النشطة بالألوان
    pub show_weights: bool,
}

struct Live {
    stroke: Stroke,
    settings: Settings,
    /// مستوى السحب: نقطة وعمودي
    anchor: V3,
    view: V3,
    last: V3,
    face: usize,
    whole: bool,
}

/// تقاطع الشعاع مع مستوى
fn on_plane(o: V3, d: V3, p: V3, n: V3) -> Option<V3> {
    let k = dot(d, n);
    (k.abs() > 1e-6).then(|| add(o, mul(d, dot(sub(p, o), n) / k)))
}

impl Engine {
    pub fn new(scene: Scene) -> Engine {
        Engine { scene, settings: Settings::default(), detail: 0.0, live: None, pen: [false; 3], show_weights: false }
    }

    /// الإعدادات كأرقام من الواجهة
    pub fn set(&mut self, a: &[f32]) {
        if a.len() < 16 {
            return;
        }
        let s = &mut self.settings;
        s.brush = BRUSHES[(a[0] as usize).min(BRUSHES.len() - 1)];
        s.radius = a[1].clamp(0.01, 2.0);
        s.strength = a[2].clamp(0.0, 1.0);
        s.falloff = {
            use crate::brush::Falloff::*;
            [Smooth, Sphere, Linear, Sharp, Flat][(a[3] as usize).min(4)]
        };
        s.invert = a[4] > 0.5;
        s.mirror = [a[5] > 0.5, a[6] > 0.5, a[7] > 0.5];
        s.radial = (a[8] as u32).clamp(1, 24);
        s.radial_axis = (a[9] as usize).min(2);
        s.spacing = a[10].clamp(0.05, 1.0);
        s.jitter = a[11].clamp(0.0, 1.0);
        s.auto_topology = a[12] > 0.5;
        s.auto_face_set = a[13] > 0.5;
        s.auto_cavity = a[14].clamp(-1.0, 1.0);
        self.detail = a[15].max(0.0);
        s.texture = a.get(16).map_or(0, |&v| (v as u8).min(4));
        s.texture_scale = a.get(17).map_or(0.08, |&v| v.clamp(0.02, 0.5));
        self.pen = [a.get(18).is_some_and(|&v| v > 0.5), a.get(19).is_some_and(|&v| v > 0.5), a.get(20).is_some_and(|&v| v > 0.5)];
    }

    /// ضغط القلم (0..1) وميله (راديان من العمودي)
    pub fn pressure(&mut self, pressure: f32, tilt: f32) {
        let pen = self.pen;
        let Some(live) = self.live.as_mut() else { return };
        let p = pressure.clamp(0.05, 1.5);
        let base = self.settings;
        live.settings.radius = if pen[0] { base.radius * (0.35 + 0.65 * p) } else { base.radius };
        let mut st = if pen[1] { base.strength * p } else { base.strength };
        if pen[2] {
            st *= 1.0 - (tilt / std::f32::consts::FRAC_PI_2).clamp(0.0, 0.8);
        }
        live.settings.strength = st.clamp(0.0, 1.0);
    }

    /// نزول الإصبع. false إذا ما لمس المجسم
    pub fn down(&mut self, o: V3, d: V3) -> Option<Vec<u32>> {
        let obj = self.scene.objects.get(self.scene.active)?;
        if !obj.visible {
            return None;
        }
        let (p, face) = obj.mesh.raycast(o, d)?;
        let s = self.settings;
        let whole = self.detail > 0.0 && !s.brush.drags() && s.brush != Brush::Mask;
        if whole {
            let o = &mut self.scene.objects[self.scene.active];
            o.history.whole("نحت ديناميكي", &o.mesh);
        }
        let mut live = Live { stroke: Stroke::default(), settings: s, anchor: p, view: d, last: p, face, whole };
        let changed = if s.brush.drags() {
            live.stroke.grab_start(&self.scene.objects[self.scene.active].mesh, &s, p, face);
            Vec::new()
        } else {
            self.dab(&mut live, p, [0.0; 3])
        };
        self.live = Some(live);
        Some(changed)
    }

    fn dab(&mut self, live: &mut Live, p: V3, drag: V3) -> Vec<u32> {
        let o = &mut self.scene.objects[self.scene.active];
        if live.whole {
            let before = o.mesh.tris.len();
            if before < 400_000 {
                edit::dyntopo(&mut o.mesh, p, live.settings.radius, self.detail);
                if o.mesh.tris.len() != before {
                    o.version += 1;
                    // الأرقام تغيرت فما تنفع ذاكرة الضربة القديمة
                    live.stroke = Stroke::default();
                }
            }
            live.face = live.face.min(o.mesh.tris.len().saturating_sub(1));
        }
        live.stroke.dab(&mut o.mesh, &live.settings, p, live.face, drag)
    }

    pub fn drag(&mut self, o: V3, d: V3) -> Vec<u32> {
        let Some(mut live) = self.live.take() else { return Vec::new() };
        let s = live.settings;
        let mut changed = Vec::new();
        if s.brush.drags() {
            if let Some(to) = on_plane(o, d, live.anchor, live.view) {
                changed = live.stroke.grab_to(&mut self.scene.objects[self.scene.active].mesh, &s, to);
            }
        } else {
            let target = if s.brush == Brush::SnakeHook {
                on_plane(o, d, live.last, live.view)
            } else {
                self.scene.objects[self.scene.active].mesh.raycast(o, d).map(|(p, f)| {
                    live.face = f;
                    p
                })
            };
            if let Some(to) = target {
                let step = (s.radius * s.spacing).max(1e-3);
                for _ in 0..12 {
                    let gap = dist(to, live.last);
                    if gap < step {
                        break;
                    }
                    let next = lerp(live.last, to, step / gap);
                    let pull = sub(next, live.last);
                    changed.extend(self.dab(&mut live, next, pull));
                    live.last = next;
                }
            }
        }
        self.live = Some(live);
        changed.sort_unstable();
        changed.dedup();
        changed
    }

    pub fn up(&mut self) {
        if let Some(live) = self.live.take() {
            if !live.whole {
                let name = if live.settings.brush == Brush::Mask { "رسم قناع" } else { "نحت" };
                self.scene.object().history.stroke(name, &live.stroke);
            }
        }
    }

    /// تحديد أوجه بالضغط. angle صفر = مثلث وياه جاره المسطح
    pub fn pick(&mut self, o: V3, d: V3, add_to: bool, angle: f32) -> usize {
        let Some((_, face)) = self.scene.object().mesh.raycast(o, d) else {
            if !add_to {
                self.scene.selected.clear();
            }
            return self.scene.selected.len();
        };
        let found = edit::flat_region(&self.scene.objects[self.scene.active].mesh, face, angle.max(0.02));
        if !add_to {
            self.scene.selected.clear();
        }
        self.scene.selected.extend(found);
        self.scene.selected.sort_unstable();
        self.scene.selected.dedup();
        self.scene.selected.len()
    }

    /// تحديد رأس (mode 0) أو حافة (mode 1) أو نقطة طوبولوجيا (mode 2)
    pub fn pick_point(&mut self, o: V3, d: V3, mode: u32, add_to: bool) -> usize {
        let Some((p, face)) = self.scene.object().mesh.raycast(o, d) else {
            if !add_to {
                self.scene.picked.clear();
            }
            return 0;
        };
        let m = &self.scene.objects[self.scene.active].mesh;
        if mode == 2 {
            let (lo, hi) = m.bounds();
            let n = norm(m.face_cross(face));
            let weld = dist(lo, hi) * 0.02;
            self.scene.retopo.tap(p, n, weld);
            return self.scene.retopo.pos.len();
        }
        let found = if mode == 0 {
            vec![crate::extra::nearest_vertex(m, face, p)]
        } else {
            let e = crate::extra::nearest_edge(m, face, p);
            vec![e.0, e.1]
        };
        if !add_to {
            self.scene.picked.clear();
        }
        for v in found {
            if !self.scene.picked.contains(&v) {
                self.scene.picked.push(v);
            }
        }
        self.scene.picked.len()
    }

    /// تلوين: target 0 على الرؤوس، 1 على الصورة. يرجع true إذا تلون شي
    pub fn paint(&mut self, o: V3, d: V3, start: bool, target: u32) -> bool {
        let color = self.scene.color;
        let s = self.settings;
        let Some((p, _)) = self.scene.object().mesh.raycast(o, d) else { return false };
        if target >= 2 {
            // 2 يضيف وزن، 3 يمسح
            return self.scene.weight_dab(p, s.radius, s.strength, target == 2);
        }
        let index = self.scene.active;
        let object = &mut self.scene.objects[index];
        if target == 1 && (object.mesh.paint.texture.is_empty() || object.mesh.paint.uv.is_empty()) {
            return false;
        }
        if start {
            object.history.whole("تلوين", &object.mesh);
        }
        if target == 1 {
            crate::paint::texture_dab(&mut object.mesh, p, s.radius, s.strength, s.falloff, color) > 0
        } else {
            !crate::paint::vertex_dab(&mut object.mesh, p, s.radius, s.strength, s.falloff, color).is_empty()
        }
    }

    /// قناع/تحديد بمنطقة على الشاشة. what: 0 قناع، 1 مسح قناع، 2 مجموعة أوجه، 3 تحديد أوجه
    pub fn region(&mut self, r: &ops::Region, mvp: &[f32; 16], w: f32, h: f32, what: u32) -> usize {
        let i = self.scene.active;
        let m: &Mesh = &self.scene.objects[i].mesh;
        let verts = ops::inside_region(m, mvp, w, h, r);
        match what {
            0 | 1 => {
                let o = &mut self.scene.objects[i];
                o.history.whole("قناع", &o.mesh);
                ops::mask_region(&mut self.scene.objects[i].mesh, &verts, if what == 0 { 1.0 } else { 0.0 });
                self.scene.objects[i].version += 1;
            }
            2 => self.scene.change("مجموعة أوجه", |m| {
                ops::face_set_from(m, &verts);
            }),
            _ => {
                let set: std::collections::HashSet<u32> = verts.iter().copied().collect();
                self.scene.selected = (0..m.tris.len()).filter(|&f| m.tris[f].iter().all(|v| set.contains(v))).collect();
                return self.scene.selected.len();
            }
        }
        verts.len()
    }
}
