//! الكاميرات والأضواء وإعدادات التصيير والخط الزمني.
use crate::math::*;

pub const FPS: f32 = 24.0;
pub const MAX_CAMS: usize = 8;
pub const MAX_LIGHTS: usize = 8;
const KEY: usize = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub eye: V3,
    pub target: V3,
    pub roll: f32,
    /// البعد البؤري بالملم (الحساس 24 ملم ارتفاع)
    pub focal: f32,
    pub ortho: bool,
    pub ortho_scale: f32,
    pub dof: bool,
    pub aperture: f32,
    /// رقم المجسم الي يتركز عليه (0 = الهدف)
    pub focus: u32,
    /// تتبع مجسم (0 = بدون)
    pub track: u32,
    /// منحني تمشي عليه (0 = بدون)
    pub path: u32,
    pub path_offset: f32,
    pub shake: f32,
    pub shake_speed: f32,
    /// (إطار، [عين3 هدف3 ميلان بؤري متوازي مسار])
    pub keys: Vec<(u32, [f32; KEY])>,
}

impl Default for Camera {
    fn default() -> Camera {
        Camera {
            eye: [2.2, 1.2, 3.6], target: [0.0; 3], roll: 0.0, focal: 50.0, ortho: false, ortho_scale: 2.6, dof: false,
            aperture: 0.4, focus: 0, track: 0, path: 0, path_offset: 0.0, shake: 0.0, shake_speed: 1.0, keys: Vec::new(),
        }
    }
}

impl Camera {
    fn state(&self) -> [f32; KEY] {
        [self.eye[0], self.eye[1], self.eye[2], self.target[0], self.target[1], self.target[2], self.roll, self.focal, self.ortho_scale, self.path_offset]
    }
    fn apply(&mut self, s: [f32; KEY]) {
        self.eye = [s[0], s[1], s[2]];
        self.target = [s[3], s[4], s[5]];
        (self.roll, self.focal, self.ortho_scale, self.path_offset) = (s[6], s[7], s[8], s[9]);
    }

    /// (أمام، يمين، فوق) بدون الميلان
    fn basis(&self) -> (V3, V3, V3) {
        let f = norm(sub(self.target, self.eye));
        let up = if f[1].abs() > 0.999 { [0.0, 0.0, -1.0] } else { [0.0, 1.0, 0.0] };
        let r = norm(cross(f, up));
        (f, r, cross(r, f))
    }

    /// حركات الكاميرا: 0 دولي، 1 جانبي، 2 رافعة، 3 استدارة أفقية، 4 إمالة، 5 ميلان
    pub fn rig(&mut self, kind: u32, amount: f32) {
        let (f, r, _) = self.basis();
        match kind {
            0 => {
                let d = dist(self.eye, self.target);
                self.eye = add(self.eye, mul(f, amount.min(d - 0.1)));
            }
            1 => {
                self.eye = add(self.eye, mul(r, amount));
                self.target = add(self.target, mul(r, amount));
            }
            2 => {
                self.eye[1] += amount;
                self.target[1] += amount;
            }
            3 => self.target = add(self.eye, rotate(sub(self.target, self.eye), [0.0, 1.0, 0.0], amount)),
            4 => {
                let turned = add(self.eye, rotate(sub(self.target, self.eye), r, amount));
                if norm(sub(turned, self.eye))[1].abs() < 0.995 {
                    self.target = turned;
                }
            }
            _ => self.roll += amount,
        }
    }

    pub fn set_key(&mut self, frame: u32) {
        let s = self.state();
        match self.keys.binary_search_by_key(&frame, |k| k.0) {
            Ok(i) => self.keys[i].1 = s,
            Err(i) => self.keys.insert(i, (frame, s)),
        }
    }

    /// حالة الكاميرا بإطار: تنعيم بين المفاتيح
    pub fn at(&self, frame: f32) -> Camera {
        let mut c = self.clone();
        let k = &self.keys;
        if k.is_empty() {
            return c;
        }
        let i = k.partition_point(|k| (k.0 as f32) <= frame);
        let s = if i == 0 {
            k[0].1
        } else if i == k.len() {
            k[i - 1].1
        } else {
            let (a, b) = (k[i - 1], k[i]);
            let t = (frame - a.0 as f32) / (b.0 - a.0) as f32;
            let t = t * t * (3.0 - 2.0 * t);
            std::array::from_fn(|j| a.1[j] + (b.1[j] - a.1[j]) * t)
        };
        c.apply(s);
        c
    }
}

/// اهتزاز ناعم ثابت (نفس الإطار = نفس القيمة)
pub fn noise(t: f32, seed: f32) -> f32 {
    (t * 7.1 + seed).sin() * 0.5 + (t * 13.7 + seed * 2.3).sin() * 0.3 + (t * 23.3 + seed * 5.1).sin() * 0.2
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// 0 شمس، 1 نقطة، 2 مصباح موجه، 3 مساحة
    pub kind: u8,
    pub pos: V3,
    pub target: V3,
    pub color: V3,
    pub power: f32,
    pub radius: f32,
    /// زاوية المصباح الموجه
    pub angle: f32,
    pub shadow: bool,
}

impl Light {
    pub fn new(kind: u8) -> Light {
        let power = [1.0, 3.0, 4.0, 3.0][kind.min(3) as usize];
        Light { kind: kind.min(3), pos: [2.0, 2.5, 2.0], target: [0.0; 3], color: [1.0, 0.95, 0.88], power, radius: 0.3, angle: 0.8, shadow: true }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub cameras: Vec<Camera>,
    pub camera: usize,
    /// (إطار، كاميرا): تبديل الكاميرا أثناء التشغيل
    pub markers: Vec<(u32, u8)>,
    pub lights: Vec<Light>,
    pub light: usize,
    pub world: V3,
    pub world_power: f32,
    pub ao: bool,
    pub contact: bool,
    pub shadows: bool,
    pub softness: f32,
    /// عينات ضبابية الحركة (1 = بدون)
    pub blur: u32,
    pub transparent: bool,
    pub line_art: bool,
    pub width: u32,
    pub height: u32,
    pub frame: u32,
    pub end: u32,
    /// إعدادات اللقطة المتقدمة (الترتيب بـ GRADE)
    pub grade: [f32; GRADE],
    /// لكل ضوء: رقم المجسم الي يضويه بس (0 = الكل)
    pub links: [u32; 8],
    /// لكل ضوء: مجموعته، ولكل مجموعة: قوتها
    pub groups: [u32; 8],
    pub gains: [f32; 4],
}

/// 0 حساس (ملم)، 1 تشوه العدسة، 2 أنامورفيك، 3 غالق متدحرج، 4 التعريض، 5 تحويل العرض (0 عادي 1 فلمي 2 ACES)،
/// 6 تظليل الأطراف، 7 انحراف لوني، 8 البيئة (0 العالم 1 استوديو 2 غروب 3 ليل)، 9 ضباب، 10 إضاءة حجمية،
/// 11 ارتداد الضوء، 12 طبقة العرض، 13 توهج، 14 تباين، 15 إشباع
pub const GRADE: usize = 16;
pub const NEUTRAL: [f32; GRADE] = [24.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0];

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            cameras: vec![Camera::default()], camera: 0, markers: Vec::new(), lights: vec![Light::new(0)], light: 0,
            world: [0.45, 0.5, 0.62], world_power: 0.6, ao: true, contact: false, shadows: true, softness: 1.0, blur: 1,
            transparent: false, line_art: false, width: 1280, height: 720, frame: 0, end: 72,
            grade: NEUTRAL, links: [0; 8], groups: [0; 8], gains: [1.0; 4],
        }
    }
}

impl Stage {
    pub fn cam(&mut self) -> &mut Camera {
        self.camera = self.camera.min(self.cameras.len() - 1);
        &mut self.cameras[self.camera]
    }

    /// الكاميرا الفعالة بإطار: آخر علامة قبله، وإلا المختارة
    pub fn active_at(&self, frame: f32) -> usize {
        let marked = self.markers.iter().filter(|m| m.0 as f32 <= frame).max_by_key(|m| m.0).map(|m| m.1 as usize);
        marked.unwrap_or(self.camera).min(self.cameras.len() - 1)
    }

    /// لقطة الإطار: [عين3 هدف3 فوق3 زاوية_رأسية متوازي مقياس عمق مسافة_التركيز فتحة].
    /// center: مركز مجسم برقمه، path: موقع على منحني مجسم
    pub fn shot(&self, frame: f32, center: &dyn Fn(u32) -> Option<V3>, path: &dyn Fn(u32, f32) -> Option<V3>) -> [f32; 15] {
        let mut c = self.cameras[self.active_at(frame)].at(frame);
        if c.path != 0 {
            if let Some(p) = path(c.path, c.path_offset) {
                c.eye = p;
            }
        }
        if let Some(p) = center(c.track) {
            c.target = p;
        }
        if c.shake > 0.0 {
            let t = frame / FPS * c.shake_speed;
            let jitter = [noise(t, 1.0), noise(t, 4.0), noise(t, 9.0)];
            c.eye = add(c.eye, mul(jitter, c.shake * 0.5));
            c.target = add(c.target, mul(jitter, c.shake));
        }
        let (f, _, up) = c.basis();
        let up = rotate(up, f, c.roll);
        let focus = center(c.focus).unwrap_or(c.target);
        let fov = 2.0 * (self.grade[0] * 0.5 / c.focal.max(1.0)).atan().to_degrees();
        [c.eye[0], c.eye[1], c.eye[2], c.target[0], c.target[1], c.target[2], up[0], up[1], up[2], fov,
            c.ortho as u8 as f32, c.ortho_scale, c.dof as u8 as f32, dist(c.eye, focus), c.aperture]
    }

    /// اللقطة ثم العالم والأضواء والإعدادات (للرسم)
    pub fn pack(&self, frame: f32, center: &dyn Fn(u32) -> Option<V3>, path: &dyn Fn(u32, f32) -> Option<V3>) -> Vec<f32> {
        let mut o = self.shot(frame, center, path).to_vec();
        o.extend(mul(self.world, self.world_power));
        o.push(self.lights.len() as f32);
        for (i, l) in self.lights.iter().enumerate() {
            o.push(l.kind as f32);
            o.extend(l.pos);
            o.extend(norm(sub(l.target, l.pos)));
            let gain = self.gains[self.groups.get(i).copied().unwrap_or(0).min(3) as usize];
            o.extend(mul(l.color, l.power * gain));
            o.extend([l.radius, l.angle.cos(), l.shadow as u8 as f32]);
        }
        o.extend([self.ao as u8 as f32, self.contact as u8 as f32, self.shadows as u8 as f32, self.softness, self.blur as f32,
            self.transparent as u8 as f32, self.line_art as u8 as f32, self.width as f32, self.height as f32]);
        o.extend(self.grade);
        o.extend(self.links.map(|v| v as f32));
        o
    }

    /// أوامر المشهد السينمائي. None إذا الأمر مو من هنا
    pub fn command(&mut self, name: &str, a: &[f32], active_id: u32, color: V3) -> Option<bool> {
        let arg = |i: usize, d: f32| a.get(i).copied().filter(|v| v.is_finite()).unwrap_or(d);
        let on = |i: usize| arg(i, 0.0) > 0.5;
        let frame = self.frame;
        Some(match name {
            "grade_set" => {
                let i = arg(0, 0.0) as usize;
                let limits: [(f32, f32); GRADE] = [(4.0, 80.0), (-0.5, 0.5), (1.0, 2.5), (-1.0, 1.0), (-4.0, 4.0), (0.0, 2.0), (0.0, 1.0), (0.0, 1.0),
                    (0.0, 3.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0), (0.0, 9.0), (0.0, 1.0), (0.5, 2.0), (0.0, 2.0)];
                if i >= GRADE { return Some(false); }
                self.grade[i] = arg(1, NEUTRAL[i]).clamp(limits[i].0, limits[i].1);
                true
            }
            "grade_reset" => { self.grade = NEUTRAL; self.links = [0; 8]; self.groups = [0; 8]; self.gains = [1.0; 4]; true }
            "light_link" => {
                if self.light >= 8 { return Some(false); }
                self.links[self.light] = if on(0) { active_id } else { 0 };
                true
            }
            "light_group" => {
                if self.light >= 8 { return Some(false); }
                self.groups[self.light] = (arg(0, 0.0) as u32).min(3);
                true
            }
            "lamp_gain" => {
                self.gains[(arg(0, 0.0) as usize).min(3)] = arg(1, 1.0).clamp(0.0, 8.0);
                true
            }
            "cam_add" => {
                if self.cameras.len() >= MAX_CAMS { return Some(false); }
                let c = self.cam().clone();
                self.cameras.push(Camera { keys: Vec::new(), ..c });
                self.camera = self.cameras.len() - 1;
                true
            }
            "cam_remove" => {
                if self.cameras.len() < 2 { return Some(false); }
                let gone = self.camera;
                self.cameras.remove(gone);
                self.markers.retain(|m| m.1 as usize != gone);
                for m in &mut self.markers {
                    if m.1 as usize > gone { m.1 -= 1; }
                }
                self.camera = 0;
                true
            }
            "cam_pick" => { self.camera = (arg(0, 0.0) as usize).min(self.cameras.len() - 1); true }
            "cam_rig" => {
                self.cam().rig(arg(0, 0.0) as u32, arg(1, 0.2));
                true
            }
            "cam_view" => {
                // الواجهة تدز عين وهدف العرض الحالي (قفل الكاميرا على العرض)
                let c = self.cam();
                c.eye = [arg(0, 2.0), arg(1, 1.0), arg(2, 3.0)];
                c.target = [arg(3, 0.0), arg(4, 0.0), arg(5, 0.0)];
                c.roll = 0.0;
                true
            }
            "cam_set" => {
                let v = arg(1, 0.0);
                let c = self.cam();
                match arg(0, 0.0) as u32 {
                    0 => c.focal = v.clamp(8.0, 300.0),
                    1 => c.ortho = v > 0.5,
                    2 => c.ortho_scale = v.clamp(0.2, 40.0),
                    3 => c.dof = v > 0.5,
                    4 => c.aperture = v.clamp(0.0, 2.0),
                    5 => c.shake = v.clamp(0.0, 0.5),
                    6 => c.shake_speed = v.clamp(0.1, 6.0),
                    7 => c.path_offset = v.clamp(0.0, 1.0),
                    _ => return Some(false),
                }
                true
            }
            // يربط الكاميرا بالمجسم النشط: 0 تركيز، 1 تتبع، 2 مسار؛ القيمة 0 تفك الربط
            "cam_link" => {
                let id = if on(1) { active_id } else { 0 };
                let c = self.cam();
                match arg(0, 0.0) as u32 {
                    0 => c.focus = id,
                    1 => c.track = id,
                    _ => c.path = id,
                }
                true
            }
            "cam_key" => { self.cam().set_key(frame); true }
            "cam_key_delete" => {
                let c = self.cam();
                let n = c.keys.len();
                c.keys.retain(|k| k.0 != frame);
                c.keys.len() != n
            }
            "cam_follow_keys" => {
                // مفتاحين: المسار من بدايته لنهايته على طول المشهد
                let end = self.end;
                let c = self.cam();
                if c.path == 0 { return Some(false); }
                c.path_offset = 0.0;
                c.set_key(0);
                c.path_offset = 1.0;
                c.set_key(end);
                true
            }
            "marker_set" => {
                let cam = self.camera as u8;
                self.markers.retain(|m| m.0 != frame);
                self.markers.push((frame, cam));
                self.markers.sort_unstable();
                true
            }
            "marker_delete" => {
                let n = self.markers.len();
                self.markers.retain(|m| m.0 != frame);
                self.markers.len() != n
            }
            "frame" => {
                self.frame = (arg(0, 0.0).max(0.0) as u32).min(self.end);
                let (i, f) = (self.active_at(self.frame as f32), self.frame as f32);
                self.camera = i;
                let posed = self.cameras[i].at(f);
                self.cameras[i] = posed;
                true
            }
            "frame_end" => {
                self.end = (arg(0, 72.0) as u32).clamp(1, 2000);
                self.frame = self.frame.min(self.end);
                true
            }
            "light_add" => {
                if self.lights.len() >= MAX_LIGHTS { return Some(false); }
                self.lights.push(Light::new(arg(0, 1.0) as u8));
                self.light = self.lights.len() - 1;
                true
            }
            "light_remove" => {
                if self.lights.is_empty() { return Some(false); }
                self.lights.remove(self.light.min(self.lights.len() - 1));
                self.light = 0;
                true
            }
            "light_pick" => { self.light = (arg(0, 0.0) as usize).min(self.lights.len().saturating_sub(1)); true }
            "light_set" | "light_move" | "light_color" => {
                let i = self.light;
                let Some(l) = self.lights.get_mut(i) else { return Some(false) };
                match name {
                    "light_color" => l.color = color,
                    "light_move" => {
                        let k = (arg(0, 0.0) as usize).min(2);
                        l.pos[k] += arg(1, 0.3);
                    }
                    _ => {
                        let v = arg(1, 0.0);
                        match arg(0, 0.0) as u32 {
                            0 => l.power = v.clamp(0.0, 100.0),
                            1 => l.radius = v.clamp(0.01, 3.0),
                            2 => l.angle = v.clamp(0.05, 1.5),
                            3 => l.shadow = v > 0.5,
                            _ => return Some(false),
                        }
                    }
                }
                true
            }
            "world_color" => { self.world = color; true }
            "render_set" => {
                let v = arg(1, 0.0);
                match arg(0, 0.0) as u32 {
                    0 => self.ao = v > 0.5,
                    1 => self.contact = v > 0.5,
                    2 => self.shadows = v > 0.5,
                    3 => self.softness = v.clamp(0.0, 4.0),
                    4 => self.blur = (v as u32).clamp(1, 16),
                    5 => self.transparent = v > 0.5,
                    6 => self.line_art = v > 0.5,
                    7 => self.world_power = v.clamp(0.0, 4.0),
                    8 => (self.width, self.height) = match v as u32 { 0 => (1280, 720), 1 => (1920, 1080), 2 => (720, 1280), 3 => (1080, 1080), _ => (854, 480) },
                    _ => return Some(false),
                }
                true
            }
            _ => return None,
        })
    }

    /// صيغة الحفظ: أرقام f32
    pub fn save(&self) -> Vec<f32> {
        let mut o = vec![self.cameras.len() as f32, self.camera as f32, self.lights.len() as f32, self.light as f32, self.markers.len() as f32];
        for c in &self.cameras {
            o.extend(c.state());
            o.extend([c.ortho as u8 as f32, c.dof as u8 as f32, c.aperture, c.focus as f32, c.track as f32, c.path as f32, c.shake, c.shake_speed, c.keys.len() as f32]);
            for k in &c.keys {
                o.push(k.0 as f32);
                o.extend(k.1);
            }
        }
        for l in &self.lights {
            o.push(l.kind as f32);
            o.extend(l.pos);
            o.extend(l.target);
            o.extend(l.color);
            o.extend([l.power, l.radius, l.angle, l.shadow as u8 as f32]);
        }
        for m in &self.markers {
            o.extend([m.0 as f32, m.1 as f32]);
        }
        o.extend(self.world);
        o.extend([self.world_power, self.ao as u8 as f32, self.contact as u8 as f32, self.shadows as u8 as f32, self.softness, self.blur as f32,
            self.transparent as u8 as f32, self.line_art as u8 as f32, self.width as f32, self.height as f32, self.frame as f32, self.end as f32]);
        o.extend(self.grade);
        o.extend(self.links.iter().chain(&self.groups).map(|&v| v as f32));
        o.extend(self.gains);
        o
    }

    pub fn load(a: &[f32]) -> Option<Stage> {
        if a.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let mut it = a.iter().copied();
        let mut next = move || it.next();
        macro_rules! n { () => { next()? }; }
        macro_rules! v3 { () => { [n!(), n!(), n!()] }; }
        let (nc, camera, nl, light, nm) = (n!() as usize, n!() as usize, n!() as usize, n!() as usize, n!() as usize);
        if nc == 0 || nc > MAX_CAMS || nl > MAX_LIGHTS || nm > 4096 {
            return None;
        }
        let mut s = Stage { cameras: Vec::new(), lights: Vec::new(), camera: camera.min(nc - 1), light, ..Stage::default() };
        for _ in 0..nc {
            let mut c = Camera::default();
            let mut state = [0.0; KEY];
            for x in &mut state {
                *x = n!();
            }
            c.apply(state);
            (c.ortho, c.dof, c.aperture) = (n!() > 0.5, n!() > 0.5, n!());
            (c.focus, c.track, c.path, c.shake, c.shake_speed) = (n!() as u32, n!() as u32, n!() as u32, n!(), n!());
            let keys = n!() as usize;
            if keys > 4096 {
                return None;
            }
            for _ in 0..keys {
                let f = n!() as u32;
                let mut k = [0.0; KEY];
                for x in &mut k {
                    *x = n!();
                }
                c.keys.push((f, k));
            }
            c.keys.sort_by_key(|k| k.0);
            c.keys.dedup_by_key(|k| k.0);
            s.cameras.push(c);
        }
        for _ in 0..nl {
            let kind = (n!() as u8).min(3);
            let (pos, target, color) = (v3!(), v3!(), v3!());
            s.lights.push(Light { kind, pos, target, color, power: n!(), radius: n!(), angle: n!(), shadow: n!() > 0.5 });
        }
        for _ in 0..nm {
            s.markers.push((n!() as u32, n!() as u8));
        }
        s.world = v3!();
        s.world_power = n!();
        (s.ao, s.contact, s.shadows, s.softness) = (n!() > 0.5, n!() > 0.5, n!() > 0.5, n!());
        s.blur = (n!() as u32).clamp(1, 16);
        (s.transparent, s.line_art) = (n!() > 0.5, n!() > 0.5);
        (s.width, s.height) = ((n!() as u32).clamp(16, 4096), (n!() as u32).clamp(16, 4096));
        (s.frame, s.end) = (n!() as u32, (n!() as u32).clamp(1, 2000));
        // الملفات القديمة تنتهي هنا
        if let Some(first) = next() {
            s.grade[0] = first.clamp(4.0, 80.0);
            for i in 1..GRADE {
                s.grade[i] = next()?;
            }
            for i in 0..8 {
                s.links[i] = next()? as u32;
            }
            for i in 0..8 {
                s.groups[i] = (next()? as u32).min(3);
            }
            for i in 0..4 {
                s.gains[i] = next()?;
            }
        }
        Some(s)
    }
}
