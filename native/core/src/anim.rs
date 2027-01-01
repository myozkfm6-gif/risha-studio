//! الخط الزمني: تقييم المفاتيح والإطارات الوسيطة.
use crate::model::*;

/// منحنى easing Godot (للتوافق مع المشاريع المستوردة).
pub fn godot_ease(x: f32, c: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if c > 0.0 {
        if c < 1.0 {
            1.0 - (1.0 - x).powf(1.0 / c)
        } else {
            x.powf(c)
        }
    } else if c < 0.0 {
        if x < 0.5 {
            (x * 2.0).powf(-c) * 0.5
        } else {
            (1.0 - (1.0 - (x - 0.5) * 2.0).powf(-c)) * 0.5 + 0.5
        }
    } else {
        0.0
    }
}

pub fn shape(interp: Interp, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match interp {
        Interp::Linear => t,
        Interp::Step => 0.0,
        Interp::Ease => t * t * (3.0 - 2.0 * t),
        Interp::EaseIn => t * t * t,
        Interp::EaseOut => 1.0 - (1.0 - t).powi(3),
        Interp::Pow { c } => godot_ease(t, c),
        Interp::Back { s } => { let u = t - 1.0; 1.0 + (s + 1.0) * u * u * u + s * u * u }
        Interp::BackInOut { s } => {
            let s2 = s * 1.525;
            if t < 0.5 { ((2.0 * t).powi(2) * ((s2 + 1.0) * 2.0 * t - s2)) / 2.0 }
            else { ((2.0 * t - 2.0).powi(2) * ((s2 + 1.0) * (t * 2.0 - 2.0) + s2) + 2.0) / 2.0 }
        }
        Interp::Bounce => bounce_out(t),
        Interp::Bezier { x1, y1, x2, y2 } => cubic_bezier(t, x1, y1, x2, y2),
        Interp::Elastic => {
            if t <= 0.0 || t >= 1.0 { t } else { 2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * (2.0 * std::f32::consts::PI / 3.0)).sin() + 1.0 }
        }
    }
}

fn bounce_out(t: f32) -> f32 {
    let (n1, d1) = (7.5625, 2.75);
    if t < 1.0 / d1 { n1 * t * t }
    else if t < 2.0 / d1 { let u = t - 1.5 / d1; n1 * u * u + 0.75 }
    else if t < 2.5 / d1 { let u = t - 2.25 / d1; n1 * u * u + 0.9375 }
    else { let u = t - 2.625 / d1; n1 * u * u + 0.984375 }
}

/// قيمة المسار عند إطار (قد يكون كسرياً). `None` إذا لا توجد مفاتيح.
/// إذا الهدف مكرر: نرجّع الإطار لداخل مدى مفاتيح مساره (كل الهدف بنفس المدى حتى تبقى القنوات متزامنة).
pub fn cycle_frame(doc: &Document, t: &Track, frame: f32) -> f32 {
    if doc.cycles.is_empty() || !doc.cycles.contains(&t.target) { return frame; }
    let (mut a, mut b) = (f32::MAX, f32::MIN);
    for tr in doc.tracks.iter().filter(|x| x.target == t.target) {
        if let (Some(f), Some(l)) = (tr.keys.first(), tr.keys.last()) { a = a.min(f.frame); b = b.max(l.frame); }
    }
    let len = b - a;
    if len < 1.0 || frame <= b { return frame; }
    a + (frame - a).rem_euclid(len)
}

/// مقدار تقدم المسار النسبي: (آخر قيمة − أول قيمة) × عدد الدورات الكاملة الي خلصت. للمكان فقط يتراكم.
fn cycle_gain(doc: &Document, t: &Track, frame: f32) -> f32 {
    if !matches!(t.channel, Channel::X | Channel::Y) || !doc.cycles.contains(&t.target) { return 0.0; }
    let (mut a, mut b) = (f32::MAX, f32::MIN);
    for tr in doc.tracks.iter().filter(|x| x.target == t.target) {
        if let (Some(f), Some(l)) = (tr.keys.first(), tr.keys.last()) { a = a.min(f.frame); b = b.max(l.frame); }
    }
    if b - a < 1.0 || frame <= b { return 0.0; }
    let (Some(first), Some(last)) = (t.keys.first(), t.keys.last()) else { return 0.0 };
    (last.value - first.value) * ((frame - a) / (b - a)).floor()
}

pub fn sample(keys: &[Key], frame: f32, angular: bool) -> Option<f32> {
    let first = keys.first()?;
    if frame <= first.frame {
        return Some(first.value);
    }
    let last = keys.last().unwrap();
    if frame >= last.frame {
        return Some(last.value);
    }
    // بحث ثنائي عن المقطع
    let i = keys.partition_point(|k| k.frame <= frame).max(1) - 1;
    let a = keys[i];
    let b = keys[(i + 1).min(keys.len() - 1)];
    let span = b.frame - a.frame;
    if span <= 0.0 {
        return Some(b.value);
    }
    let s = shape(a.interp, (frame - a.frame) / span);
    let mut dv = b.value - a.value;
    if angular {
        // أقصر طريق للدوران
        dv = crate::geom::wrap_angle(dv);
    }
    Some(a.value + dv * s)
}

/// التحويل المحلي لكل عظمة عند إطار: [x,y,rot,sx,sy].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
}

impl Local {
    pub fn rest(b: &Bone) -> Local {
        Local { x: b.x, y: b.y, rot: b.rot, sx: b.sx, sy: b.sy }
    }
}

#[derive(Clone)]
pub struct Pose {
    pub locals: Vec<Local>,
    /// رقم المنطقة لكل طبقة صورة (بنفس ترتيب الطبقات) والشفافية.
    pub layer_region: Vec<Option<u32>>,
    pub layer_opacity: Vec<f32>,
    /// إزاحة ترتيب الرسم لكل طبقة (ترتيب متحرك/حسب الاتجاه).
    pub layer_z: Vec<f32>,
    /// قيمة كل عصا تحكم [x, y] بنفس ترتيب doc.controllers.
    pub controllers: Vec<[f32; 2]>,
    /// الكاميرا [x, y, zoom, rot].
    pub camera: [f32; 4],
    /// تقريب الكاميرا ثلاثي الأبعاد (موجب = لكدام نحو المشهد).
    pub camera_z: f32,
    /// حركة الطبقة كلها [dx, dy, دوران بالراديان, حجم] (مسار الحركة المرسوم والرموز).
    pub layer_move: Vec<[f32; 4]>,
    /// إزاحة نقاط خطوط من العظام الذكية (معرّف الخط → إزاحة كل نقطة) قبل التشويه بالعظام.
    pub stroke_off: std::collections::HashMap<Id, Vec<[f32; 2]>>,
    /// ألوان خطوط تغيّرها العظام الذكية (بترتيب Stroke::paint).
    pub stroke_grad: std::collections::HashMap<Id, [f32; 4]>,
    pub stroke_paint: std::collections::HashMap<Id, Vec<u32>>,
    /// الخيار المختار بكل طبقة تبديل (نفس ترتيب doc.switches).
    pub switch_sel: Vec<u32>,
    /// استدارة الشخصيات ولفة راسها (عظمة المحور، القناة، القيمة).
    pub turns: Vec<(Id, Channel, f32)>,
}

impl Pose {
    pub fn rest(doc: &Document) -> Pose {
        Pose {
            locals: doc.bones.iter().map(Local::rest).collect(),
            layer_region: doc.layers.iter().map(|l| l.image.as_ref().map(|i| i.region)).collect(),
            layer_opacity: doc.layers.iter().map(|l| l.opacity).collect(),
            layer_z: vec![0.0; doc.layers.len()],
            layer_move: vec![[0.0, 0.0, 0.0, 1.0]; doc.layers.len()],
            controllers: doc.controllers.iter().map(|c| c.value).collect(),
            camera: doc.camera.as_ref().map_or([0.0, 0.0, 1.0, 0.0], |c| [c.x, c.y, c.zoom, c.rot]),
            camera_z: 0.0,
            stroke_off: Default::default(),
            stroke_paint: Default::default(),
            stroke_grad: Default::default(),
            switch_sel: doc.switches.iter().map(|s| s.default).collect(),
            turns: vec![],
        }
    }
}

/// وضع الإطار كامل: المفاتيح والتحكم ثم الفيزياء والمؤثرات.
pub fn evaluate(doc: &Document, frame: f32) -> Pose {
    let mut pose = evaluate_keys(doc, frame);
    crate::fx::apply(doc, frame, &mut pose);
    crate::more::pose(doc, frame, &mut pose);
    pose
}

/// وضع الإطار من المفاتيح ووحدات التحكم فقط (بدون الفيزياء).
pub fn evaluate_keys(doc: &Document, frame0: f32) -> Pose {
    let mut pose = Pose::rest(doc);
    let relative = if doc.meta.contains_key("cycle_relative") { crate::moho_extras::relative_cycles(doc) } else { vec![] };
    for t in &doc.tracks {
        let frame = cycle_frame(doc, t, frame0);
        match t.target {
            Target::Bone(id) => {
                let Some(bi) = doc.bone_index(id) else { continue };
                let angular = t.channel == Channel::Rot;
                let Some(v) = sample(&t.keys, frame, angular) else { continue };
                let v = v + if relative.contains(&t.target) { cycle_gain(doc, t, frame0) } else { 0.0 };
                let l = &mut pose.locals[bi];
                match t.channel {
                    Channel::X => l.x = v,
                    Channel::Y => l.y = v,
                    Channel::Rot => l.rot = v,
                    Channel::Sx => l.sx = v,
                    Channel::Sy => l.sy = v,
                    Channel::Turn | Channel::LookX | Channel::LookY => pose.turns.push((id, t.channel, v)),
                    _ => {}
                }
            }
            Target::Layer(id) => {
                let Some(li) = doc.layer_index(id) else { continue };
                match t.channel {
                    Channel::Frame => {
                        // تبديل المناطق دائماً بخطوة (بدون مزج)
                        if let Some(v) = sample_step(&t.keys, frame) {
                            let n = doc.layers[li].image.as_ref().map_or(0, |i| i.regions.len());
                            if n > 0 {
                                pose.layer_region[li] = Some((v.round().max(0.0) as u32).min(n as u32 - 1));
                            }
                        }
                    }
                    Channel::Opacity => {
                        if let Some(v) = sample(&t.keys, frame, false) {
                            pose.layer_opacity[li] = v.clamp(0.0, 1.0);
                        }
                    }
                    Channel::Z => {
                        if let Some(v) = sample_step(&t.keys, frame) {
                            pose.layer_z[li] = v;
                        }
                    }
                    Channel::X | Channel::Y | Channel::Rot | Channel::Sx => {
                        if let Some(v) = sample(&t.keys, frame, t.channel == Channel::Rot) {
                            let k = match t.channel { Channel::X => 0, Channel::Y => 1, Channel::Rot => 2, _ => 3 };
                            pose.layer_move[li][k] = v;
                        }
                    }
                    _ => {}
                }
            }
            Target::Controller(id) => {
                let Some(ci) = doc.controllers.iter().position(|c| c.id == id) else { continue };
                let Some(v) = sample(&t.keys, frame, false) else { continue };
                match t.channel {
                    Channel::X => pose.controllers[ci][0] = v.clamp(-1.0, 1.0),
                    Channel::Y => pose.controllers[ci][1] = v.clamp(-1.0, 1.0),
                    _ => {}
                }
            }
            Target::Camera => {
                let Some(v) = sample(&t.keys, frame, t.channel == Channel::Rot) else { continue };
                match t.channel {
                    Channel::X => pose.camera[0] = v,
                    Channel::Y => pose.camera[1] = v,
                    Channel::Sx => pose.camera[2] = v.clamp(0.05, 50.0),
                    Channel::Rot => pose.camera[3] = v,
                    Channel::Z => pose.camera_z = v,
                    _ => {}
                }
            }
        }
    }
    apply_strips(doc, frame0, &mut pose);
    crate::control::apply(doc, &mut pose);
    if let Some(l) = &doc.live {
        for (id, ch, v) in &l.bones {
            let Some(i) = doc.bone_index(*id) else { continue };
            let b = &mut pose.locals[i];
            match ch { Channel::X => b.x = *v, Channel::Y => b.y = *v, Channel::Rot => b.rot = *v, Channel::Sx => b.sx = *v, Channel::Sy => b.sy = *v, _ => {} }
        }
    }
    crate::smart::apply(doc, frame0, &mut pose);
    if doc.plus.is_some() { crate::plus::hide_off(doc, frame0, &mut pose.layer_opacity); }
    pose
}

/// الإطار داخل الشريط (أو None إذا الشريط مو شغّال بهالإطار).
pub fn strip_time(s: &Strip, frame: f32) -> Option<f32> {
    if s.muted || s.length <= 0.0 { return None; }
    // طبقة الحركة تشتغل على طول المشهد
    if s.layer { return Some((frame - s.start).max(0.0)); }
    let t = (frame - s.start) * s.speed.max(0.01);
    let total = s.length * s.repeat.max(1) as f32;
    if t < 0.0 || t > total + 1e-4 { return None; }
    if t >= total - 1e-4 { return Some(s.length); }
    Some(t % s.length)
}

/// دخول وخروج تدريجي للشريط (مزج بين حركتين).
pub fn strip_fade(s: &Strip, frame: f32) -> f32 {
    let el = frame - s.start;
    let total = s.length * s.repeat.max(1) as f32 / s.speed.max(0.01);
    let ramp = |d: Option<f32>, x: f32| match d { Some(d) if d > 0.0 => (x / d).clamp(0.0, 1.0), _ => 1.0 };
    let k = ramp(s.fade_in, el).min(ramp(s.fade_out, total - el));
    k * k * (3.0 - 2.0 * k)
}

fn apply_strips(doc: &Document, frame: f32, pose: &mut Pose) {
    let mut order: Vec<&Strip> = doc.strips.iter().collect();
    order.sort_by_key(|s| s.lane.unwrap_or(0));
    for s in order {
        let Some(tt) = strip_time(s, frame) else { continue };
        let k = s.influence.clamp(0.0, 1.0) * strip_fade(s, frame);
        for t in &s.tracks {
            let Target::Bone(id) = t.target else { continue };
            let Some(bi) = doc.bone_index(id) else { continue };
            let angular = t.channel == Channel::Rot;
            let Some(v) = sample(&t.keys, tt, angular) else { continue };
            let rest = &doc.bones[bi];
            let l = &mut pose.locals[bi];
            let (cur, base) = match t.channel {
                Channel::X => (&mut l.x, rest.x), Channel::Y => (&mut l.y, rest.y), Channel::Rot => (&mut l.rot, rest.rot),
                Channel::Sx => (&mut l.sx, rest.sx), Channel::Sy => (&mut l.sy, rest.sy), _ => continue,
            };
            let scale = matches!(t.channel, Channel::Sx | Channel::Sy);
            *cur = if s.additive {
                if scale { *cur * (1.0 + (v / base.max(1e-4) - 1.0) * k) } else { *cur + (v - base) * k }
            } else if angular {
                *cur + crate::geom::wrap_angle(v - *cur) * k
            } else {
                *cur + (v - *cur) * k
            };
        }
    }
}

fn sample_step(keys: &[Key], frame: f32) -> Option<f32> {
    let first = keys.first()?;
    if frame < first.frame {
        return Some(first.value);
    }
    let i = keys.partition_point(|k| k.frame <= frame).max(1) - 1;
    Some(keys[i].value)
}

/// يضع مفتاحاً (أو يستبدله إن وجد بنفس الإطار) ويحافظ على الترتيب.
pub fn upsert_key(keys: &mut Vec<Key>, k: Key) -> Option<Key> {
    if let Some(e) = keys.iter_mut().find(|e| (e.frame - k.frame).abs() < 1e-4) {
        let old = *e;
        *e = k;
        return Some(old);
    }
    let i = keys.partition_point(|e| e.frame < k.frame);
    keys.insert(i, k);
    None
}

/// cubic-bezier: نلگه u الي x(u)=t (نيوتن ثم تنصيف)، ونرجّع y(u).
pub fn cubic_bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    let (x1, x2) = (x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0));
    let b = |u: f32, a: f32, c: f32| { let v = 1.0 - u; 3.0 * v * v * u * a + 3.0 * v * u * u * c + u * u * u };
    let db = |u: f32, a: f32, c: f32| { let v = 1.0 - u; 3.0 * v * v * a + 6.0 * v * u * (c - a) + 3.0 * u * u * (1.0 - c) };
    let mut u = t;
    for _ in 0..8 {
        let e = b(u, x1, x2) - t; if e.abs() < 1e-6 { return b(u, y1, y2); }
        let d = db(u, x1, x2); if d.abs() < 1e-6 { break; }
        u = (u - e / d).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32); u = t;
    for _ in 0..40 { let x = b(u, x1, x2); if (x - t).abs() < 1e-6 { break; } if x < t { lo = u } else { hi = u } u = (lo + hi) / 2.0; }
    b(u, y1, y2)
}
