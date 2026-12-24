//! هندسة ثنائية الأبعاد: مصفوفة تحويل أفينية ونقاط.
//! التحويل يحوّل (x,y) إلى (a*x + c*y + tx, b*x + d*y + ty).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Default for Affine {
    fn default() -> Self {
        Affine::IDENTITY
    }
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    pub fn translate(x: f32, y: f32) -> Affine {
        Affine { tx: x, ty: y, ..Affine::IDENTITY }
    }

    pub fn rotate(r: f32) -> Affine {
        let (s, c) = r.sin_cos();
        Affine { a: c, b: s, c: -s, d: c, tx: 0.0, ty: 0.0 }
    }

    pub fn scale(sx: f32, sy: f32) -> Affine {
        Affine { a: sx, b: 0.0, c: 0.0, d: sy, tx: 0.0, ty: 0.0 }
    }

    /// T * R * S — ترتيب التحويل المحلي لكل عظمة وجزء.
    pub fn trs(x: f32, y: f32, rot: f32, sx: f32, sy: f32) -> Affine {
        let (s, c) = rot.sin_cos();
        Affine { a: c * sx, b: s * sx, c: -s * sy, d: c * sy, tx: x, ty: y }
    }

    /// self * o (يطبّق o أولاً ثم self).
    pub fn mul(&self, o: &Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            tx: self.a * o.tx + self.c * o.ty + self.tx,
            ty: self.b * o.tx + self.d * o.ty + self.ty,
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.tx, self.b * x + self.d * y + self.ty)
    }

    pub fn det(&self) -> f32 {
        self.a * self.d - self.b * self.c
    }

    pub fn invert(&self) -> Option<Affine> {
        let det = self.det();
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let id = 1.0 / det;
        let a = self.d * id;
        let b = -self.b * id;
        let c = -self.c * id;
        let d = self.a * id;
        Some(Affine { a, b, c, d, tx: -(a * self.tx + c * self.ty), ty: -(b * self.tx + d * self.ty) })
    }

    /// زاوية المحور السيني بعد التحويل.
    pub fn angle(&self) -> f32 {
        self.b.atan2(self.a)
    }

    /// مقياس المحورين (الإشارة على sy عند الانعكاس).
    pub fn scale_xy(&self) -> (f32, f32) {
        let sx = (self.a * self.a + self.b * self.b).sqrt();
        let sy = if sx > 0.0 { self.det() / sx } else { (self.c * self.c + self.d * self.d).sqrt() };
        (sx, sy)
    }

    pub fn to_array(&self) -> [f32; 6] {
        [self.a, self.b, self.c, self.d, self.tx, self.ty]
    }

    pub fn from_array(v: [f32; 6]) -> Affine {
        Affine { a: v[0], b: v[1], c: v[2], d: v[3], tx: v[4], ty: v[5] }
    }

    pub fn is_finite(&self) -> bool {
        self.to_array().iter().all(|v| v.is_finite())
    }
}

pub fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (ax - bx) * (ax - bx) + (ay - by) * (ay - by)
}

/// مربع المسافة من نقطة إلى قطعة مستقيمة، ومعامل الإسقاط t∈[0,1].
pub fn seg_dist2(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> (f32, f32) {
    let (dx, dy) = (bx - ax, by - ay);
    let l2 = dx * dx + dy * dy;
    let t = if l2 <= 1e-12 { 0.0 } else { (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0) };
    let (qx, qy) = (ax + dx * t, ay + dy * t);
    (dist2(px, py, qx, qy), t)
}

/// اختبار نقطة داخل مضلع (even-odd).
pub fn point_in_polygon(x: f32, y: f32, poly: &[(f32, f32)]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn wrap_angle(a: f32) -> f32 {
    let mut a = a % (std::f32::consts::TAU);
    if a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    } else if a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
}

/// مقارنة أرقام ما تنهار إذا طلع رقم فاسد (NaN) من ملف خربان: الفاسد يصير بالطرف، والباقي ترتيبه مثل العادي.
pub trait Fcmp { fn fcmp(&self, o: &Self) -> std::cmp::Ordering; }
impl Fcmp for f32 { fn fcmp(&self, o: &f32) -> std::cmp::Ordering { self.partial_cmp(o).unwrap_or_else(|| self.total_cmp(o)) } }
impl Fcmp for f64 { fn fcmp(&self, o: &f64) -> std::cmp::Ordering { self.partial_cmp(o).unwrap_or_else(|| self.total_cmp(o)) } }
