//! التحريك: منحنيات القيم ومفاتيحها ومعدلاتها، والحركات المسماة.
use serde::{Deserialize, Serialize};

/// الهدف: نوع (0 عظم، 1 مجسم، 2 شكل، 3 ضوء)، رقم العنصر، رقم الخاصية
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub struct Target {
    pub kind: u8,
    pub id: u32,
    pub prop: u8,
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Key {
    pub t: f32,
    pub v: f32,
    /// 0 بيزيه، 1 خطي، 2 ثابت
    pub interp: u8,
    /// 0 تلقائي، 1 بطيء بالبداية، 2 بطيء بالنهاية، 3 بطيء بالطرفين
    pub ease: u8,
    /// ميل المقبض (قيمة لكل إطار) إذا انعدل بمحرر المنحنيات
    pub slope: Option<f32>,
}

#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Driver {
    pub source: Option<Target>,
    pub factor: f32,
    pub offset: f32,
    /// 0 خطي، 1 جيب، 2 جيب تمام
    pub wave: u8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Channel {
    pub target: Target,
    pub keys: Vec<Key>,
    pub cycle: bool,
    pub noise: f32,
    pub noise_speed: f32,
    /// خطوة المعدل المتقطع (0 مطفي)
    pub step: f32,
    /// امتداد خطي خارج المفاتيح
    pub extrapolate: bool,
    pub driver: Driver,
}

impl Channel {
    pub fn new(target: Target) -> Channel {
        Channel { target, keys: Vec::new(), cycle: false, noise: 0.0, noise_speed: 0.5, step: 0.0, extrapolate: false, driver: Driver::default() }
    }

    pub fn set(&mut self, t: f32, v: f32) {
        let t = t.round();
        match self.keys.binary_search_by(|k| k.t.total_cmp(&t)) {
            Ok(i) => self.keys[i].v = v,
            Err(i) => {
                let (interp, ease) = if i > 0 { (self.keys[i - 1].interp, self.keys[i - 1].ease) } else { (0, 0) };
                self.keys.insert(i, Key { t, v, interp, ease, slope: None });
            }
        }
    }

    pub fn remove(&mut self, t: f32) -> bool {
        let before = self.keys.len();
        self.keys.retain(|k| (k.t - t).abs() >= 0.5);
        before != self.keys.len()
    }

    /// ميل المنحني عند مفتاح
    pub fn slope(&self, i: usize) -> f32 {
        if let Some(s) = self.keys[i].slope {
            return s;
        }
        let k = &self.keys;
        if i == 0 || i + 1 >= k.len() {
            return 0.0;
        }
        // عند القمم نخلي المماس مستوي حتى ما يتجاوز
        if (k[i].v - k[i - 1].v) * (k[i + 1].v - k[i].v) <= 0.0 {
            0.0
        } else {
            (k[i + 1].v - k[i - 1].v) / (k[i + 1].t - k[i - 1].t)
        }
    }

    fn inside(&self, t: f32) -> f32 {
        let k = &self.keys;
        let i = match k.binary_search_by(|x| x.t.total_cmp(&t)) {
            Ok(i) => return k[i].v,
            Err(i) => i - 1,
        };
        let (a, b) = (k[i], k[i + 1]);
        let d = b.t - a.t;
        let mut u = (t - a.t) / d;
        u = match a.ease {
            1 => u * u,
            2 => 1.0 - (1.0 - u) * (1.0 - u),
            3 => u * u * (3.0 - 2.0 * u),
            _ => u,
        };
        match a.interp {
            2 => a.v,
            1 => a.v + (b.v - a.v) * u,
            _ if a.ease != 0 => a.v + (b.v - a.v) * u,
            _ => {
                let (m0, m1) = (self.slope(i) * d, self.slope(i + 1) * d);
                let (u2, u3) = (u * u, u * u * u);
                a.v * (2.0 * u3 - 3.0 * u2 + 1.0) + m0 * (u3 - 2.0 * u2 + u) + b.v * (-2.0 * u3 + 3.0 * u2) + m1 * (u3 - u2)
            }
        }
    }

    pub fn eval(&self, mut t: f32) -> Option<f32> {
        let (first, last) = (*self.keys.first()?, *self.keys.last()?);
        if self.step >= 1.0 {
            t = (t / self.step).floor() * self.step;
        }
        if self.cycle && last.t > first.t {
            t = first.t + (t - first.t).rem_euclid(last.t - first.t);
        }
        let n = self.keys.len();
        let mut v = if t <= first.t {
            let s = if self.extrapolate && n > 1 { (self.keys[1].v - first.v) / (self.keys[1].t - first.t) } else { 0.0 };
            first.v + s * (t - first.t)
        } else if t >= last.t {
            let s = if self.extrapolate && n > 1 { (last.v - self.keys[n - 2].v) / (last.t - self.keys[n - 2].t) } else { 0.0 };
            last.v + s * (t - last.t)
        } else {
            self.inside(t)
        };
        if self.noise > 0.0 {
            let x = t * self.noise_speed + self.target.id as f32 * 1.7 + self.target.prop as f32 * 0.9;
            v += self.noise * ((x * 1.3).sin() * 0.6 + (x * 2.9 + 1.0).sin() * 0.3 + (x * 5.3 + 2.0).sin() * 0.1);
        }
        Some(v)
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Action {
    pub name: String,
    pub channels: Vec<Channel>,
    pub markers: Vec<f32>,
    /// مدى المعاينة (0،0 = كل المشهد)
    pub range: (f32, f32),
    /// إعادة تعيين الزمن: (الزمن المعروض، زمن الحركة)
    pub remap: Vec<(f32, f32)>,
}

impl Action {
    pub fn new(name: String) -> Action {
        Action { name, channels: Vec::new(), markers: Vec::new(), range: (0.0, 0.0), remap: Vec::new() }
    }

    pub fn channel(&mut self, target: Target) -> &mut Channel {
        if let Some(i) = self.channels.iter().position(|c| c.target == target) {
            return &mut self.channels[i];
        }
        self.channels.push(Channel::new(target));
        self.channels.last_mut().unwrap()
    }

    pub fn find(&self, target: Target) -> Option<&Channel> {
        self.channels.iter().find(|c| c.target == target)
    }

    pub fn time(&self, t: f32) -> f32 {
        let r = &self.remap;
        if r.len() < 2 {
            return t;
        }
        if t <= r[0].0 {
            return r[0].1 + (t - r[0].0);
        }
        for w in r.windows(2) {
            if t <= w[1].0 {
                return w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0).max(1e-3);
            }
        }
        let l = r[r.len() - 1];
        l.1 + (t - l.0)
    }

    /// قيمة خاصية بزمن معين: المفاتيح أو الرابط (driver)
    pub fn value(&self, target: Target, t: f32, depth: u8) -> Option<f32> {
        let c = self.find(target)?;
        if let Some(source) = c.driver.source {
            if depth < 4 {
                let x = self.value(source, t, depth + 1).unwrap_or(0.0);
                let x = match c.driver.wave { 1 => x.sin(), 2 => x.cos(), _ => x };
                return Some(x * c.driver.factor + c.driver.offset);
            }
        }
        c.eval(self.time(t))
    }

    /// يضيف مفاتيح كل n إطار على المنحنيات الموجودة
    pub fn sample(&mut self, from: f32, to: f32, every: f32) {
        for c in &mut self.channels {
            if c.keys.len() < 2 {
                continue;
            }
            let mut t = from;
            let mut add = Vec::new();
            while t <= to {
                if let Some(v) = c.eval(t) {
                    add.push((t, v));
                }
                t += every.max(1.0);
            }
            for (t, v) in add {
                c.set(t, v);
            }
        }
    }

    /// تغيير التوقيت: يضرب أزمنة المفاتيح
    pub fn retime(&mut self, factor: f32) {
        let factor = factor.clamp(0.1, 10.0);
        for c in &mut self.channels {
            let mut keys: Vec<Key> = Vec::with_capacity(c.keys.len());
            for mut k in c.keys.drain(..) {
                k.t = (k.t * factor).round();
                k.slope = k.slope.map(|s| s / factor);
                match keys.last_mut() {
                    Some(last) if last.t >= k.t => *last = Key { t: last.t, ..k },
                    _ => keys.push(k),
                }
            }
            c.keys = keys;
        }
        for m in &mut self.markers {
            *m = (*m * factor).round();
        }
    }
}
