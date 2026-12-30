use crate::brush::*;
use crate::history::History;
use crate::math::*;
use crate::mesh::Mesh;
use crate::remesh::{boolean, voxel, Boolean};

fn front(m: &Mesh) -> ([f32; 3], usize) {
    m.raycast([0.3, 0.1, 5.0], [0.0, 0.0, -1.0]).expect("يلمس")
}

#[test]
fn primitives_are_closed_and_outward() {
    for m in [Mesh::sphere(12), Mesh::cube(5)] {
        assert!(m.is_closed());
        assert!(m.volume() > 3.0);
        assert_eq!(m.tris.len() % 12, 0);
    }
    assert!(Mesh::sphere(8).raycast([0.0, 0.0, 5.0], [0.0, 0.0, 1.0]).is_none());
}

#[test]
fn every_brush_changes_something_and_keeps_numbers_finite() {
    for b in BRUSHES {
        let mut m = Mesh::sphere(24);
        // نتوء صغير حتى تلقى فرش التسوية والتنعيم شي تشتغل عليه
        let (p, f) = front(&m);
        let mut s = Settings::default();
        Stroke::default().dab(&mut m, &s, p, f, [0.0; 3]);
        s.brush = b;
        s.radius = 0.35;
        let before: Vec<_> = m.pos.clone();
        let mut st = Stroke::default();
        let (p, f) = front(&m);
        if b.drags() {
            st.grab_start(&m, &s, p, f);
            st.grab_to(&mut m, &s, add(p, [0.1, 0.15, 0.05]));
        } else {
            st.dab(&mut m, &s, p, f, [0.02, 0.03, 0.0]);
        }
        let moved = before.iter().zip(&m.pos).filter(|(a, b)| dist(**a, **b) > 1e-6).count();
        let masked = m.mask.iter().filter(|&&k| k > 0.0).count();
        assert!(if b == Brush::Mask { masked > 0 && moved == 0 } else { moved > 0 }, "{b:?} ما غيرت شي");
        assert!(m.pos.iter().all(|p| p.iter().all(|c| c.is_finite())), "{b:?}");
    }
}

#[test]
fn symmetry_on_all_axes_and_radial() {
    let mut m = Mesh::sphere(32);
    let mut s = Settings { mirror: [true, true, true], radius: 0.2, ..Default::default() };
    let (p, f) = m.raycast([0.35, 0.3, 5.0], [0.0, 0.0, -1.0]).unwrap();
    Stroke::default().dab(&mut m, &s, p, f, [0.0; 3]);
    let raised: Vec<_> = m.pos.iter().filter(|p| len(**p) > 1.003).collect();
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                assert!(raised.iter().any(|q| q[0] * sx > 0.1 && q[1] * sy > 0.1 && q[2] * sz > 0.5));
            }
        }
    }
    let mut m = Mesh::sphere(32);
    s = Settings { mirror: [false; 3], radial: 6, radial_axis: 2, radius: 0.15, ..Default::default() };
    let (p, f) = m.raycast([0.5, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
    Stroke::default().dab(&mut m, &s, p, f, [0.0; 3]);
    let angles: std::collections::HashSet<i32> = m.pos.iter().filter(|p| len(**p) > 1.008)
        .map(|p| ((p[1].atan2(p[0]).to_degrees() + 390.0) / 60.0) as i32 % 6).collect();
    assert_eq!(angles.len(), 6);
}

#[test]
fn mask_protects_and_auto_topology_stays_on_one_shell() {
    let mut m = Mesh::sphere(24);
    for k in &mut m.mask {
        *k = 1.0;
    }
    let (p, f) = front(&m);
    assert!(Stroke::default().dab(&mut m, &Settings::default(), p, f, [0.0; 3]).is_empty());

    // كرتين متقاربتين بس مو متصلتين
    let a = Mesh::sphere(16);
    let mut pos = a.pos.clone();
    let mut tris = a.tris.clone();
    let off = pos.len() as u32;
    pos.extend(a.pos.iter().map(|p| add(*p, [2.05, 0.0, 0.0])));
    tris.extend(a.tris.iter().map(|t| t.map(|v| v + off)));
    let mut m = Mesh::new(pos, tris);
    let s = Settings { auto_topology: true, mirror: [false; 3], radius: 0.4, ..Default::default() };
    let (p, f) = m.raycast([0.97, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
    Stroke::default().dab(&mut m, &s, p, f, [0.0; 3]);
    assert!((off as usize..m.pos.len()).all(|i| dist(m.pos[i], add(a.pos[i - off as usize], [2.05, 0.0, 0.0])) < 1e-6));
}

#[test]
fn undo_redo_restores_exactly() {
    let mut m = Mesh::sphere(24);
    let start = m.pos.clone();
    let mut h = History::default();
    let mut st = Stroke::default();
    let (p, f) = front(&m);
    for _ in 0..5 {
        st.dab(&mut m, &Settings::default(), p, f, [0.0; 3]);
    }
    h.stroke("رفع", &st);
    let sculpted = m.pos.clone();
    h.whole("إعادة بناء", &m);
    m = voxel(&m, 0.12);
    let count = m.pos.len();
    assert!(h.undo(&mut m));
    assert_eq!(m.pos, sculpted);
    assert!(h.undo(&mut m));
    assert_eq!(m.pos, start);
    assert!(h.redo(&mut m) && h.redo(&mut m) && !h.redo(&mut m));
    assert_eq!(m.pos.len(), count);
    assert_eq!(h.names(), vec!["رفع", "إعادة بناء"]);
    h.go_to(&mut m, 0);
    assert_eq!(m.pos, start);
}

#[test]
fn voxel_remesh_keeps_shape_closed_and_even() {
    let mut m = Mesh::sphere(20);
    // نمط رأس مسحوب طويل (مثلثات متمططة)
    let s = Settings { brush: Brush::Grab, radius: 0.5, mirror: [false; 3], ..Default::default() };
    let mut st = Stroke::default();
    let (p, f) = m.raycast([0.0, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
    st.grab_start(&m, &s, p, f);
    st.grab_to(&mut m, &s, add(p, [0.0, 0.0, 1.2]));
    let longest = |m: &Mesh| m.tris.iter().map(|t| {
        let [a, b, c] = t.map(|v| m.pos[v as usize]);
        dist(a, b).max(dist(b, c)).max(dist(c, a))
    }).fold(0.0f32, f32::max);
    let r = voxel(&m, 0.06);
    assert!(r.is_closed(), "الشبكة مو مغلقة");
    assert!((r.volume() / m.volume() - 1.0).abs() < 0.04, "{} {}", r.volume(), m.volume());
    assert!(longest(&r) < 0.15 && longest(&m) > longest(&r));
}

#[test]
fn booleans_give_the_expected_volumes() {
    let a = Mesh::sphere(20);
    let mut b = Mesh::sphere(20);
    for p in &mut b.pos {
        p[0] += 1.0;
    }
    b.rebuild();
    let v = a.volume();
    let u = boolean(&a, &b, Boolean::Union, 0.05);
    let d = boolean(&a, &b, Boolean::Difference, 0.05);
    let i = boolean(&a, &b, Boolean::Intersect, 0.05);
    for m in [&u, &d, &i] {
        assert!(m.is_closed());
    }
    // الاتحاد + التقاطع = مجموع الحجمين، والطرح = الأول ناقص التقاطع
    assert!(((u.volume() + i.volume()) / (2.0 * v) - 1.0).abs() < 0.05);
    assert!((d.volume() - (v - i.volume())).abs() < 0.12);
}

#[test]
fn merge_by_distance_welds_duplicates() {
    let a = Mesh::cube(1);
    let mut pos = Vec::new();
    let mut tris = Vec::new();
    for t in &a.tris {
        let k = pos.len() as u32;
        pos.extend(t.map(|v| a.pos[v as usize]));
        tris.push([k, k + 1, k + 2]);
    }
    let mut m = Mesh::new(pos, tris);
    assert_eq!(m.merge_by_distance(1e-3), 36 - 8);
    assert!(m.is_closed());
}
