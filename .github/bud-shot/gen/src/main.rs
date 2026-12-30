// كرسي خشبي: كل قطعة مجسم مستقل بنواة «بُعد» (إعادة بناء، حواف مدورة، عروق خشب)
use bud::math::*;
use bud::mesh::Mesh;
use bud::remesh;
use bud::scene::Scene;

fn noise(p: V3, s: f32) -> f32 {
    ((p[0] * 5.3 + s).sin() + (p[1] * 4.1 - s * 1.7).sin() + (p[2] * 6.7 + s * 0.6).sin()) / 3.0
}

/// لوح خشب: مركز، نص الأبعاد، محور العروق، نصف قطر الحافة
fn board(c: V3, h: V3, axis: usize, round: f32, seed: f32, lean: f32) -> Mesh {
    let mut cube = Mesh::cube(12);
    let (lo, hi) = cube.bounds();
    for p in &mut cube.pos {
        for i in 0..3 {
            p[i] = ((p[i] - lo[i]) / (hi[i] - lo[i]) * 2.0 - 1.0) * h[i];
        }
    }
    cube.rebuild();
    let mut m = remesh::voxel(&cube, 0.011);
    let mut colors = Vec::with_capacity(m.pos.len());
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    for p in &mut m.pos {
        let q = [0, 1, 2].map(|i| p[i].clamp(-h[i] + round, h[i] - round));
        let d = sub(*p, q);
        let n = if len(d) > 1e-6 { norm(d) } else { [0.0, 1.0, 0.0] };
        if len(d) > 1e-6 {
            *p = add(q, mul(n, round));
        }
        // حلقات الخشب حول قلب الجذع، ممطوطة على طول اللوح
        let wob = noise(mul(*p, 1.6), seed) * 0.035;
        let r = ((p[a] - 0.23 - wob).powi(2) + (p[b] + 0.31 + wob).powi(2)).sqrt() + p[axis] * 0.035;
        let ring = (r * 34.0).fract();
        let line = (1.0 - (ring - 0.5).abs() * 2.0).powi(5);
        let grain = noise([p[a] * 40.0, p[b] * 40.0, p[axis] * 2.0], seed) * 0.5 + 0.5;
        let tone = lerp([0.62, 0.36, 0.17], [0.50, 0.27, 0.11], grain);
        colors.push(lerp(tone, [0.27, 0.13, 0.05], line * 0.85));
        // نحت خفيف: أخاديد العروق
        *p = sub(*p, mul(n, line * 0.004));
    }
    for p in &mut m.pos {
        // ميلان المسند للخلف
        p[2] -= lean * (p[1] + c[1] - 0.02).max(0.0);
        *p = add(*p, c);
    }
    m.rebuild();
    m.paint.colors = colors;
    m
}

fn main() {
    let mut s = Scene::new();
    s.objects.clear();
    s.color = [1.0, 1.0, 1.0];
    s.add("المقعد", board([0.0, 0.0, 0.0], [0.55, 0.055, 0.52], 0, 0.03, 1.0, 0.0));
    for (i, x) in [-0.45f32, 0.45].iter().enumerate() {
        s.add("رجل أمامية", board([*x, -0.48, 0.42], [0.06, 0.45, 0.06], 1, 0.022, 2.0 + i as f32, 0.0));
        s.add("رجل ومسند", board([*x, 0.05, -0.43], [0.062, 0.98, 0.058], 1, 0.022, 4.0 + i as f32, 0.17));
    }
    s.add("سند جانبي", board([-0.45, -0.55, 0.0], [0.03, 0.04, 0.40], 2, 0.016, 7.0, 0.0));
    s.add("سند جانبي", board([0.45, -0.55, 0.0], [0.03, 0.04, 0.40], 2, 0.016, 8.0, 0.0));
    s.add("سند أمامي", board([0.0, -0.42, 0.42], [0.42, 0.035, 0.028], 0, 0.015, 9.0, 0.0));
    s.add("عارضة علوية", board([0.0, 0.92, -0.43], [0.43, 0.10, 0.038], 0, 0.028, 10.0, 0.17));
    s.add("عارضة سفلية", board([0.0, 0.30, -0.43], [0.43, 0.045, 0.034], 0, 0.018, 11.0, 0.17));
    for (i, x) in [-0.22f32, 0.0, 0.22].iter().enumerate() {
        s.add("قضيب المسند", board([*x, 0.585, -0.43], [0.045, 0.27, 0.024], 1, 0.014, 12.0 + i as f32, 0.17));
    }
    let tris: usize = s.objects.iter().map(|o| o.mesh.tris.len()).sum();
    println!("objects {} tris {tris}", s.objects.len());
    std::fs::write("chair.bud", s.save()).unwrap();
}
