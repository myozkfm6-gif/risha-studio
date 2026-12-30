//! تحويل أفيني 3×4 (أعمدة المحاور والإزاحة) لحسابات العظام.
use crate::math::*;

#[derive(Clone, Copy, Debug)]
pub struct M {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

pub const I: M = M { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], t: [0.0; 3] };

impl Default for M {
    fn default() -> M { I }
}

impl M {
    #[inline]
    pub fn dir(&self, v: V3) -> V3 {
        [
            self.x[0] * v[0] + self.y[0] * v[1] + self.z[0] * v[2],
            self.x[1] * v[0] + self.y[1] * v[1] + self.z[1] * v[2],
            self.x[2] * v[0] + self.y[2] * v[1] + self.z[2] * v[2],
        ]
    }
    #[inline]
    pub fn point(&self, p: V3) -> V3 { add(self.dir(p), self.t) }

    pub fn mul(&self, b: &M) -> M { M { x: self.dir(b.x), y: self.dir(b.y), z: self.dir(b.z), t: self.point(b.t) } }

    pub fn inverse(&self) -> M {
        let (a, b, c) = (self.x, self.y, self.z);
        let det = dot(a, cross(b, c));
        if det.abs() < 1e-12 {
            return I;
        }
        // صفوف المعكوس
        let r0 = mul(cross(b, c), 1.0 / det);
        let r1 = mul(cross(c, a), 1.0 / det);
        let r2 = mul(cross(a, b), 1.0 / det);
        let inv = M { x: [r0[0], r1[0], r2[0]], y: [r0[1], r1[1], r2[1]], z: [r0[2], r1[2], r2[2]], t: [0.0; 3] };
        M { t: mul(inv.dir(self.t), -1.0), ..inv }
    }

    /// T(loc) · R(euler XYZ) · S(scale)
    pub fn trs(loc: V3, rot: V3, scale: V3) -> M {
        let turn = |v: V3| {
            let v = rotate(v, [1.0, 0.0, 0.0], rot[0]);
            let v = rotate(v, [0.0, 1.0, 0.0], rot[1]);
            rotate(v, [0.0, 0.0, 1.0], rot[2])
        };
        M { x: mul(turn([1.0, 0.0, 0.0]), scale[0]), y: mul(turn([0.0, 1.0, 0.0]), scale[1]), z: mul(turn([0.0, 0.0, 1.0]), scale[2]), t: loc }
    }

    pub fn scale_of(&self) -> V3 { [len(self.x), len(self.y), len(self.z)] }

    /// زوايا أويلر XYZ من محاور المصفوفة
    pub fn euler(&self) -> V3 {
        let (x, y, z) = (norm(self.x), norm(self.y), norm(self.z));
        let ry = (-x[2]).clamp(-1.0, 1.0).asin();
        if x[2].abs() > 0.9999 {
            [(-z[1]).atan2(y[1]), ry, 0.0]
        } else {
            [y[2].atan2(z[2]), ry, x[1].atan2(x[0])]
        }
    }

    /// يدور المحاور (بدون نقل) حوالين محور
    pub fn turned(&self, axis: V3, angle: f32) -> M {
        M { x: rotate(self.x, axis, angle), y: rotate(self.y, axis, angle), z: rotate(self.z, axis, angle), t: self.t }
    }

    /// أقل دوران يخلي المحور y باتجاه d
    pub fn aim(&self, d: V3) -> M {
        let (a, b) = (norm(self.y), norm(d));
        let c = cross(a, b);
        let s = len(c);
        if s < 1e-6 {
            return if dot(a, b) > 0.0 { *self } else { self.turned(norm(self.x), std::f32::consts::PI) };
        }
        self.turned(mul(c, 1.0 / s), s.atan2(dot(a, b)))
    }

    /// مزج تحويلين مع الحفاظ على التعامد والقياس
    pub fn blend(&self, to: &M, k: f32) -> M {
        if k >= 0.999 {
            return *to;
        }
        if k <= 0.001 {
            return *self;
        }
        let (sa, sb) = (self.scale_of(), to.scale_of());
        let s = lerp(sa, sb, k);
        let y = norm(lerp(norm(self.y), norm(to.y), k));
        let x0 = lerp(norm(self.x), norm(to.x), k);
        let x = norm(sub(x0, mul(y, dot(x0, y))));
        let z = cross(x, y);
        M { x: mul(x, s[0]), y: mul(y, s[1]), z: mul(z, s[2]), t: lerp(self.t, to.t, k) }
    }
}
