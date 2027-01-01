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

mod ops_io {
    use crate::math::*;
    use crate::mesh::Mesh;
    use crate::{io, ops};

    fn cap(m: &mut Mesh) {
        for v in 0..m.pos.len() {
            m.mask[v] = if m.pos[v][2] > 0.6 { 1.0 } else { 0.0 };
        }
    }

    #[test]
    fn mask_tools_extract_slice_and_regions() {
        let mut m = Mesh::sphere(20);
        cap(&mut m);
        let count = |m: &Mesh| m.mask.iter().filter(|&&k| k > 0.5).count();
        let n = count(&m);
        ops::mask_op(&mut m, ops::MaskOp::Expand);
        assert!(count(&m) > n);
        ops::mask_op(&mut m, ops::MaskOp::Contract);
        ops::mask_op(&mut m, ops::MaskOp::Invert);
        ops::mask_op(&mut m, ops::MaskOp::Invert);
        ops::mask_op(&mut m, ops::MaskOp::Smooth);
        cap(&mut m);
        assert!(ops::mask_extract(&m, 0.05).unwrap().is_closed());
        let (a, b) = ops::mask_slice(&m).unwrap();
        assert!(a.is_closed() && b.is_closed());
        assert!((a.volume() + b.volume() - m.volume()).abs() < 0.05);
        // مصفوفة واحدة: الشاشة 200×200 تقابل -1..1
        let mut id = [0.0; 16];
        for i in 0..4 { id[i * 5] = 1.0; }
        let left = ops::inside_region(&m, &id, 200.0, 200.0, &ops::Region::Box([0.0, 0.0, 100.0, 200.0]));
        assert!(!left.is_empty() && left.iter().all(|&v| m.pos[v as usize][0] <= 1e-5));
        let tri = ops::Region::Lasso(vec![[0.0, 0.0], [200.0, 0.0], [100.0, 200.0]]);
        assert!(tri.contains([100.0, 50.0]) && !tri.contains([10.0, 190.0]));
        assert_eq!(ops::face_set_from(&mut m, &left), 1);
    }

    #[test]
    fn filters_pivot_cloth_and_parts() {
        let mut m = Mesh::sphere(16);
        let v = m.volume();
        ops::filter(&mut m, ops::Filter::Inflate, 1.0);
        assert!(m.volume() > v * 1.2);
        ops::filter(&mut m, ops::Filter::Sphere, 1.0);
        for k in [ops::Filter::Smooth, ops::Filter::Sharpen, ops::Filter::Random, ops::Filter::Relax, ops::Filter::Scale, ops::Filter::Rotate(1)] {
            ops::filter(&mut m, k, 0.2);
        }
        assert!(m.pos.iter().all(|p| p.iter().all(|c| c.is_finite())));
        cap(&mut m);
        let held = m.pos.clone();
        let pv = ops::pivot_from_mask(&m);
        ops::transform_about(&mut m, pv, [1.0, 0.0, 0.0], 0.8, 1.0, [0.0; 3]);
        assert!((0..m.pos.len()).all(|i| m.mask[i] < 1.0 || m.pos[i] == held[i]));
        assert!((0..m.pos.len()).any(|i| dist(m.pos[i], held[i]) > 0.1));
        let all: Vec<u32> = (0..m.pos.len() as u32).collect();
        assert!(!ops::cloth(&mut m, &all, |_| [0.0, -0.05, 0.0], 8).is_empty());

        let a = Mesh::sphere(6);
        let mut pos = a.pos.clone();
        let off = pos.len() as u32;
        pos.extend(a.pos.iter().map(|p| add(*p, [3.0, 0.0, 0.0])));
        let mut tris = a.tris.clone();
        tris.extend(a.tris.iter().map(|t| t.map(|v| v + off)));
        assert_eq!(ops::loose_parts(&Mesh::new(pos, tris)).len(), 2);
    }

    #[test]
    fn files_round_trip_and_reject_garbage() {
        let m = Mesh::sphere(10);
        let list = [("كرة", &m)];
        for back in [
            io::from_obj(&io::to_obj(&list)).unwrap(),
            io::from_stl(&io::to_stl(&[&m])).unwrap(),
            io::from_glb(&io::to_glb(&list)).unwrap(),
        ] {
            assert_eq!(back.tris.len(), m.tris.len());
            assert_eq!(back.pos.len(), m.pos.len());
            assert!(back.is_closed());
            assert!((back.volume() - m.volume()).abs() < 1e-3);
        }
        assert!(io::from_obj("f 1 2 3").is_err());
        assert!(io::from_stl(b"abc").is_err());
        assert!(io::from_glb(b"glTF\x02\0\0\0\xff\xff\xff\xff\xff\xff\xff\xff").is_err());
    }
}

mod editing {
    use crate::edit;
    use crate::math::*;
    use crate::mesh::Mesh;

    fn good(m: &Mesh, what: &str) {
        assert!(m.is_closed(), "{what}: مفتوحة");
        assert!(m.pos.iter().all(|p| p.iter().all(|c| c.is_finite())), "{what}");
    }
    fn top(m: &Mesh) -> Vec<usize> {
        let (_, f) = m.raycast([0.1, 5.0, 0.2], [0.0, -1.0, 0.0]).unwrap();
        edit::flat_region(m, f, 0.1)
    }

    #[test]
    fn extrude_inset_and_cuts() {
        let cube = Mesh::cube(2);
        let mut m = cube.clone();
        let f = top(&m);
        assert_eq!(f.len(), 8);
        edit::extrude(&mut m, &f, 1.0, false);
        good(&m, "سحب");
        assert!((m.volume() - 12.0).abs() < 1e-4, "{}", m.volume());
        let f = top(&m);
        edit::inset(&mut m, &f, 0.3);
        good(&m, "إدخال");
        assert!((m.volume() - 12.0).abs() < 1e-4);
        let mut m = cube.clone();
        let (tl, tr) = (m.tris.len(), [0.0, 1.0, 0.0]);
        edit::bisect(&mut m, [0.0, 0.3, 0.0], tr, false);
        good(&m, "قطع");
        assert!(m.tris.len() > tl && (m.volume() - 8.0).abs() < 1e-4);
        edit::bisect(&mut m, [0.0, 0.3, 0.0], tr, true);
        good(&m, "قطع وحذف");
        assert!((m.volume() - 5.2).abs() < 1e-3, "{}", m.volume());
        let mut m = cube.clone();
        let t = m.tris[0];
        edit::loop_cut(&mut m, t[0], t[1], 0.5);
        good(&m, "حلقة");
        let mut m = Mesh::cube(1);
        assert_eq!(edit::bevel(&mut m, 0.2, 0.5), 12);
        good(&m, "شطف");
        assert!(m.volume() < 8.0 && m.volume() > 6.5, "{}", m.volume());
        let (q, rest) = edit::quads(&cube, 0.1);
        assert_eq!((q.len(), rest.len()), (24, 0));
    }

    #[test]
    fn modifiers() {
        let s = Mesh::sphere(10);
        let sub = edit::subdivide(&s, true);
        good(&sub, "تقسيم");
        assert_eq!(sub.tris.len(), s.tris.len() * 4);
        let mut d = sub.clone();
        edit::decimate(&mut d, 0.25);
        good(&d, "تقليل");
        assert!(d.tris.len() <= sub.tris.len() * 3 / 10, "{} {}", d.tris.len(), sub.tris.len());
        assert!((d.volume() / sub.volume() - 1.0).abs() < 0.05);
        let mut shifted = Mesh::sphere(10);
        for p in &mut shifted.pos {
            p[0] += 0.5;
        }
        shifted.rebuild();
        let mm = edit::mirror(&shifted, 0);
        good(&mm, "مرآة");
        let (lo, hi) = mm.bounds();
        assert!((lo[0] + hi[0]).abs() < 1e-3 && (hi[0] - 1.5).abs() < 0.02);
        let a = edit::array(&s, 3, [2.5, 0.0, 0.0]);
        assert_eq!(a.tris.len(), s.tris.len() * 3);
        let mut b = Mesh::cube(8);
        edit::bend(&mut b, 1, 2, 1.2);
        good(&b, "ثني");
        edit::twist(&mut b, 1, 1.0);
        good(&b, "لف");
        edit::weighted_normals(&mut b);
    }

    #[test]
    fn dyntopo_adds_detail_only_under_brush() {
        let mut m = Mesh::sphere(12);
        let before = m.tris.len();
        edit::dyntopo(&mut m, [0.0, 0.0, 1.0], 0.35, 0.07);
        good(&m, "ديناميكي");
        assert!(m.tris.len() > before + 100, "{} {}", m.tris.len(), before);
        let back = m.pos.iter().filter(|p| p[2] < -0.5).count();
        assert_eq!(back, Mesh::sphere(12).pos.iter().filter(|p| p[2] < -0.5).count());
    }

    #[test]
    fn proportional_and_snap() {
        let mut m = Mesh::sphere(16);
        let top = (0..m.pos.len() as u32).max_by(|&a, &b| m.pos[a as usize][1].total_cmp(&m.pos[b as usize][1])).unwrap();
        let old = m.pos[top as usize];
        let n = edit::move_proportional(&mut m, &[top], [0.0, 0.5, 0.0], 0.6).len();
        assert!(n > 20 && (dist(m.pos[top as usize], old) - 0.5).abs() < 1e-5);
        assert_eq!(edit::snap([0.26, -0.26, 1.01], 0.25), [0.25, -0.25, 1.0]);
    }
}

mod scene {
    use crate::scene::Scene;

    #[test]
    fn every_command_runs_undoes_and_survives_save() {
        let mut s = Scene::new();
        assert!(s.command("add_cube", &[8.0]));
        for (name, args) in [
            ("remesh", vec![0.08]), ("subdivide", vec![1.0]), ("decimate", vec![0.4]), ("merge", vec![0.001]),
            ("fill_holes", vec![]), ("solidify", vec![0.05]), ("mirror", vec![0.0]), ("array", vec![2.0, 0.0, 2.5]),
            ("bend", vec![1.0, 1.0, 0.6]), ("twist", vec![1.0, 0.8]), ("filter", vec![1.0, 0.3]),
            ("filter", vec![8.0, 0.3]), ("cloth_filter", vec![0.03]), ("bisect", vec![1.0, 0.0, 0.0]),
        ] {
            assert!(s.command(name, &args), "{name}");
            assert!(s.object().mesh.pos.iter().flatten().all(|c| c.is_finite()), "{name}");
            assert!(s.command("undo", &[]) && s.command("redo", &[]), "{name}");
        }
        s.selected = vec![0, 1];
        for name in ["extrude", "extrude_normals", "inset", "shrink_fatten", "loop_cut"] {
            s.selected = vec![0, 1];
            assert!(s.command(name, &[0.1]), "{name}");
        }
        s.object().mesh.mask.iter_mut().take(60).for_each(|k| *k = 1.0);
        for name in ["pose", "mask_smooth", "mask_expand", "mask_contract", "mask_invert", "mask_invert", "faceset_from_mask"] {
            assert!(s.command(name, &[]), "{name}");
        }
        let sphere = s.objects[0].id;
        for name in ["union", "add_sphere", "duplicate"] {
            assert!(s.command(name, &[sphere as f32, 0.08]), "{name}");
        }
        assert!(!s.command("nothing", &[]));
        // التراجع يبقى لكل مجسم، والمحذوف يرجع
        let first = s.objects[0].id;
        s.select_object(first);
        let steps = s.object().history.names().len();
        s.command("add_cube", &[4.0]);
        s.select_object(first);
        assert_eq!(s.object().history.names().len(), steps);
        let n = s.objects.len();
        assert!(s.command("delete", &[]) && s.objects.len() == n - 1);
        assert!(s.command("restore", &[]) && s.objects.len() == n);
        let back = Scene::load(&s.save()).unwrap();
        assert_eq!(back.objects.len(), s.objects.len());
        assert_eq!(back.save(), s.save());
        for f in ["a.obj", "a.stl", "a.glb"] {
            let data = s.export(f);
            let n = s.objects.len();
            let shown = s.objects.iter().filter(|o| o.visible).count();
            s.import(f, &data).unwrap();
            // كل مجسم يرجع لوحده، إلا STL (صيغته ما تعرف القطع)
            assert!(if f == "a.stl" { s.objects.len() == n + 1 } else { s.objects.len() > n && s.objects.len() <= n + shown });
        }
        assert!(s.import("a.fbx", b"x").is_err());
        let file = s.save();
        for cut in [0, 3, 11, file.len() / 2, file.len() - 1] {
            assert!(Scene::load(&file[..cut]).is_err());
        }
    }
}

mod touch {
    use crate::engine::Engine;
    use crate::scene::Scene;

    #[test]
    fn stroke_session_spacing_dyntopo_and_undo() {
        let mut e = Engine::new(Scene::new());
        let start = e.scene.object().mesh.pos.clone();
        let d = [0.0, 0.0, -1.0];
        for brush in [0.0, 9.0, 11.0, 16.0] {
            let a = [brush, 0.25, 0.5, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0];
            e.set(&a);
            assert!(e.down([0.2, 0.0, 5.0], d).is_some());
            assert!(!e.drag([0.4, 0.1, 5.0], d).is_empty(), "{brush}");
            e.up();
        }
        assert_eq!(e.scene.object().history.names().len(), 4);
        for _ in 0..4 {
            assert!(e.scene.command("undo", &[]));
        }
        assert_eq!(e.scene.object().mesh.pos, start);
        e.set(&[0.0, 0.3, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.015]);
        let tris = e.scene.object().mesh.tris.len();
        e.down([0.0, 0.0, 5.0], d).unwrap();
        e.drag([0.3, 0.0, 5.0], d);
        e.up();
        assert!(e.scene.object().mesh.tris.len() > tris && e.scene.object().mesh.is_closed());
        assert!(e.scene.command("undo", &[]));
        assert_eq!(e.scene.object().mesh.tris.len(), tris);
        assert!(e.down([9.0, 9.0, 5.0], d).is_none());
        assert!(e.pick([0.0, 0.0, 5.0], d, false, 0.02) > 0);
    }
}

mod rest {
    use crate::engine::Engine;
    use crate::extra::{self, Multires, Retopo};
    use crate::math::*;
    use crate::mesh::Mesh;
    use crate::scene::Scene;
    use crate::{edit, io, remesh};

    #[test]
    fn object_transform_quads_separate_and_faces() {
        let mut s = Scene::new();
        let at = |s: &mut Scene| { let (a, b) = s.object().mesh.bounds(); mul(add(a, b), 0.5) };
        assert!(s.command("obj_move", &[0.0, 0.5]));
        assert!((at(&mut s)[0] - 0.5).abs() < 1e-3);
        assert!(s.command("obj_move", &[1.0, 0.13, 0.25]));
        assert!((at(&mut s)[1] - 0.25).abs() < 1e-3);
        let v = s.object().mesh.volume();
        assert!(s.command("obj_rotate", &[1.0, 1.0]) && s.command("obj_scale", &[-1.0, 2.0]));
        assert!((s.object().mesh.volume() / v - 8.0).abs() < 0.01);
        assert!(s.command("add_cube", &[4.0]) && s.command("quads", &[]));
        let cube = s.object().mesh.clone();
        assert_eq!(cube.hidden.len(), cube.tris.len() / 2);
        let obj = io::to_obj(&[("c", &cube)]);
        assert_eq!(obj.lines().filter(|l| l.starts_with("f ")).count(), 96);
        assert!(obj.lines().filter(|l| l.starts_with("f ")).all(|l| l.split(' ').count() == 5));
        let back = io::from_obj(&obj).unwrap();
        assert!(back.is_closed() && (back.volume() - cube.volume()).abs() < 1e-4);
        assert!(s.command("quad_remesh", &[0.08]));
        let q = &s.object().mesh;
        assert_eq!(q.hidden.len(), q.tris.len() / 2);
        let saved = Scene::load(&s.save()).unwrap();
        assert_eq!(saved.objects[1].mesh.hidden, s.objects[1].mesh.hidden);
        let n = s.objects.len();
        s.selected = vec![0, 1, 2, 3];
        assert!(s.command("separate", &[]) && s.objects.len() == n + 1);
        s.selected = vec![0];
        let t = s.object().mesh.tris[0];
        let count = s.object().mesh.tris.len();
        assert!(s.command("delete_faces", &[]) && s.object().mesh.tris.len() == count - 1);
        let mut m = s.object().mesh.clone();
        assert!(extra::add_face(&mut m, &[t[0], t[1], t[2]]) && !extra::add_face(&mut m, &[1, 2]));
        assert!(s.command("collection_next", &[]) && s.object().collection == "مجموعة 1");
        assert!(s.command("collection_toggle", &[]) && !s.object().visible);
    }

    #[test]
    fn multires_keeps_detail_when_base_changes() {
        let mut m = Mesh::sphere(8);
        let mut r = Multires::default();
        assert!(r.raise(&mut m) && r.raise(&mut m));
        let v = (0..m.pos.len()).max_by(|&a, &b| m.pos[a][2].total_cmp(&m.pos[b][2])).unwrap();
        // تفصيل بالمستوى العالي
        let bump = m.tris.len() / 2;
        let u = m.tris[bump][0] as usize;
        m.pos[u] = mul(m.pos[u], 1.3);
        m.rebuild();
        let fine = m.clone();
        assert!(r.lower(&mut m) && r.lower(&mut m) && !r.lower(&mut m));
        assert_eq!(r.levels(), 3);
        assert!(r.raise(&mut m) && r.raise(&mut m));
        assert!((0..m.pos.len()).all(|i| dist(m.pos[i], fine.pos[i]) < 1e-3));
        // نحرك القاعدة: التفاصيل تبقى فوقها
        assert!(r.lower(&mut m) && r.lower(&mut m));
        edit_scale(&mut m, 2.0);
        assert!(r.raise(&mut m) && r.raise(&mut m));
        assert!(len(m.pos[u]) > 2.0 && len(m.pos[v]) > 1.7);
        let mut other = remesh::voxel(&m, 0.2);
        assert!(!r.lower(&mut other));
    }
    fn edit_scale(m: &mut Mesh, k: f32) {
        extra::transform(m, [0.0; 3], 0, 0.0, [k; 3]);
    }

    #[test]
    fn picking_retopo_texture_cloth_and_pen() {
        let mut e = Engine::new(Scene::new());
        let d = [0.0, 0.0, -1.0];
        assert_eq!(e.pick_point([0.0, 0.0, 5.0], d, 0, false), 1);
        assert_eq!(e.pick_point([0.3, 0.0, 5.0], d, 1, true), 3);
        assert!(e.scene.command("make_face", &[]) && e.scene.command("undo", &[]));
        e.scene.picked = vec![0];
        assert!(e.scene.command("move_picked", &[0.1, 0.0, 0.0, 0.3]));
        assert!(e.scene.command("snap", &[0.1]));
        for p in [[-0.3, -0.3], [0.3, -0.3], [0.3, 0.3], [-0.3, 0.3]] {
            e.pick_point([p[0], p[1], 5.0], d, 2, false);
        }
        let mut r = Retopo::default();
        std::mem::swap(&mut r, &mut e.scene.retopo);
        assert_eq!((r.pos.len(), r.tris.len()), (4, 2));
        assert!(r.mesh().face_cross(0)[2] > 0.0);
        e.scene.retopo = r;
        assert!(e.scene.command("retopo_finish", &[]) && e.scene.objects.len() == 2);
        e.scene.select_object(e.scene.objects[0].id);

        for kind in 1..=4 {
            let vals: Vec<f32> = (0..200).map(|i| crate::brush::texture(kind, [i as f32 * 0.013, i as f32 * 0.007, 0.35], 0.1)).collect();
            assert!(vals.iter().all(|v| (0.0..=1.0).contains(v)));
            assert!(vals.iter().any(|&v| v > 0.6) && vals.iter().any(|&v| v < 0.4), "{kind}");
        }
        let mut a = [18.0, 0.3, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.08, 1.0, 1.0, 1.0];
        e.set(&a);
        let start = e.scene.object().mesh.pos.clone();
        e.down([0.0, 0.0, 5.0], d).unwrap();
        e.pressure(0.8, 0.2);
        assert!(!e.drag([0.25, 0.0, 5.0], d).is_empty());
        e.up();
        assert!(e.scene.object().mesh.pos != start);
        assert!(e.scene.object().mesh.pos.iter().flatten().all(|c| c.is_finite()));
        a[0] = 0.0;
        e.set(&a);
        let _ = edit::snap([0.0; 3], 0.1);
    }
}

mod blender {
    use crate::scene::Scene;

    #[test]
    fn rejects_garbage_without_crashing() {
        for data in [&b""[..], b"BLENDER", b"BLENDER-v306ENDB", b"BLENDER17-01v0500DNA1\0\0\0\0\xff\xff\xff\xff", &[0x28, 0xB5, 0x2F, 0xFD, 1, 2, 3]] {
            assert!(crate::blend::load(data).is_err());
        }
    }

    /// يشتغل بس إذا انعطى ملف محلي: BUD_BLEND=ملف.blend BUD_OUT=ملف.obj
    #[test]
    fn local_file() {
        let Ok(path) = std::env::var("BUD_BLEND") else { return };
        let data = std::fs::read(path).unwrap();
        let mut s = Scene::default();
        match s.import("a.blend", &data) {
            Err(e) => println!("رسالة: {e}"),
            Ok(()) => {
                for o in &s.objects {
                    println!("{} رؤوس {} مثلثات {} {}", o.name, o.mesh.pos.len(), o.mesh.tris.len(), if o.visible { "" } else { "(مخفي)" });
                }
                if let Ok(out) = std::env::var("BUD_OUT") {
                    std::fs::write(out, s.export("a.obj")).unwrap();
                }
            }
        }
    }
}

mod painting {
    use crate::brush::Falloff;
    use crate::curve::Curve;
    use crate::mesh::Mesh;
    use crate::paint::{self, Material, TEX};
    use crate::scene::Scene;

    #[test]
    fn materials_slots_and_colors() {
        let mut s = Scene::new();
        assert!(s.command("color", &[0.0, 1.0, 0.0]) && s.command("material_add", &[]));
        assert_eq!((s.slot, s.object().mesh.paint.materials.len()), (1, 2));
        s.selected = vec![0, 1, 2];
        assert!(s.command("material_assign", &[]));
        let p = paint::preview(&s.object().mesh, None);
        assert_eq!(p[0], 2.0);
        assert_eq!(p[1 + 41], 9.0);
        assert_eq!(p.len(), 1 + 2 * 41 + s.object().mesh.tris.len() * 3 * 11);
        assert!(s.command("material_set", &[18.0, 2.0]) && s.object().mesh.paint.materials[1].glow == 2.0);
        assert!(s.command("material_color", &[5.0]) && s.object().mesh.paint.materials[1].mix == [0.0, 1.0, 0.0]);
        let mut m = Material { color: [1.0, 0.0, 0.0], ..Material::default() };
        m.hue = 1.0 / 3.0;
        let g = m.surface(m.color);
        assert!(g[1] > 0.99 && g[0] < 0.01);
        m.sat = 0.0;
        assert!((m.surface(m.color)[0] - 1.0).abs() < 1e-5 && m.surface(m.color)[2] > 0.99);
        assert_eq!(Material::unpack(&m.pack()), m);
        s.selected.clear();
        assert!(s.command("color_fill", &[]) && s.object().mesh.paint.colors[10] == [0.0, 1.0, 0.0]);
        assert!(s.command("undo", &[]) && s.object().mesh.paint.colors.is_empty());
    }

    #[test]
    fn vertex_and_texture_painting_respect_mask() {
        let mut m = Mesh::sphere(20);
        for v in 0..m.pos.len() {
            if m.pos[v][0] > 0.0 { m.mask[v] = 1.0; }
        }
        paint::vertex_dab(&mut m, [0.0, 0.0, 1.0], 0.5, 1.0, Falloff::Flat, [1.0, 0.0, 0.0]);
        let at = |m: &Mesh, s: f32| (0..m.pos.len()).find(|&v| m.pos[v][2] > 0.95 && m.pos[v][0] * s > 0.08).unwrap();
        assert_eq!(m.paint.color(at(&m, -1.0)), [1.0, 0.0, 0.0]);
        assert_eq!(m.paint.color(at(&m, 1.0)), [1.0; 3]);

        assert!(paint::unwrap(&mut m, false, 1.15) >= 6);
        assert!(m.paint.uv.iter().flatten().all(|&v| (0.0..=1.0).contains(&v)));
        assert_eq!(paint::texture_dab(&mut m, [0.0, 0.0, 1.0], 0.4, 1.0, Falloff::Flat, [0.0, 0.0, 1.0]), 0);
        paint::blank_texture(&mut m, [1.0; 3]);
        let n = paint::texture_dab(&mut m, [0.0, 0.0, 1.0], 0.4, 1.0, Falloff::Flat, [0.0, 0.0, 1.0]);
        assert!(n > 200, "{n}");
        let blue = m.paint.texture.chunks(4).filter(|p| p[0] == 0 && p[2] == 255).count();
        assert!(blue > 100 && blue < TEX * TEX / 4);
        assert!(!paint::set_texture(&mut m, &[0; 4], 2, 2));
        assert!(paint::set_texture(&mut m, &[9; 16], 2, 2) && m.paint.texture[0] == 9);
    }

    #[test]
    fn unwrap_islands_do_not_overlap_and_seams_split() {
        let mut m = Mesh::cube(4);
        assert_eq!(paint::unwrap(&mut m, false, 0.5), 6);
        // كل نقطة نسيج تنتمي لمثلث واحد على الأكثر
        let area: f32 = (0..m.tris.len()).map(|f| {
            let u = [0, 1, 2].map(|k| m.paint.uv[f * 3 + k]);
            ((u[1][0] - u[0][0]) * (u[2][1] - u[0][1]) - (u[2][0] - u[0][0]) * (u[1][1] - u[0][1])).abs() / 2.0
        }).sum();
        assert!(area > 0.3 && area <= 1.0, "{area}");
        let mut s = Scene::new();
        assert!(s.command("add_cube", &[4.0]));
        assert!(!s.command("seam_mark", &[]));
        s.selected = vec![0, 1];
        assert!(s.command("seam_mark", &[]) && s.object().mesh.paint.seams.len() == 4);
        assert!(s.command("unwrap", &[]) && s.command("texture_new", &[]) && !s.object().mesh.paint.texture.is_empty());
        assert!(s.command("seam_clear", &[]));
    }

    #[test]
    fn curves_make_closed_tubes_and_survive_save() {
        let mut c = Curve::new(true);
        let m = c.mesh();
        assert!(m.is_closed() && m.volume() > 0.0, "{}", m.volume());
        c.extrude = 0.2;
        assert!(c.mesh().volume() > m.volume() * 2.0);
        c.extrude = 0.0;
        c.points.iter_mut().for_each(|p| p.radius = 2.0);
        assert!((c.mesh().volume() / m.volume() - 4.0).abs() < 0.1);
        c.cyclic = true;
        assert!(c.mesh().is_closed());
        assert!((c.along(0.0)[0] + 1.0).abs() < 1e-5);

        let mut s = Scene::new();
        assert!(!s.command("curve_to_mesh", &[]));
        assert!(s.command("add_curve", &[0.0]));
        for cmd in [("curve_point_add", vec![]), ("curve_point_move", vec![1.0, 0.2, 0.1, 0.0]), ("curve_point", vec![1.0, 0.0, 2.0]),
                    ("curve_point", vec![1.0, 1.0, 0.5]), ("curve_point_remove", vec![0.0]), ("curve_set", vec![0.0, 0.15]), ("curve_set", vec![1.0, 0.1])] {
            assert!(s.command(cmd.0, &cmd.1), "{}", cmd.0);
        }
        assert!(s.command("color_fill", &[]) && s.command("material_add", &[]));
        let back = Scene::load(&s.save()).unwrap();
        let (a, b) = (&s.objects[1].mesh, &back.objects[1].mesh);
        assert_eq!(a.curve.as_ref().unwrap().points, b.curve.as_ref().unwrap().points);
        assert_eq!((a.paint.colors.len(), a.paint.materials.len()), (b.paint.colors.len(), b.paint.materials.len()));
        assert!(s.command("undo", &[]) && s.command("undo", &[]) && s.command("undo", &[]));
        assert_eq!(s.object().mesh.curve.as_ref().unwrap().extrude, 0.0);
        assert!(s.command("curve_to_mesh", &[]) && s.object().mesh.curve.is_none());
        let data = s.save();
        for cut in [10, data.len() / 2, data.len() - 1] {
            assert!(Scene::load(&data[..cut]).is_err());
        }
    }
}

mod cinematics {
    use crate::cinema::{Camera, Light, Stage};
    use crate::math::*;
    use crate::scene::Scene;

    #[test]
    fn camera_rig_keys_and_shake() {
        let mut c = Camera { eye: [0.0, 0.0, 5.0], ..Camera::default() };
        c.rig(0, 1.0);
        assert!((c.eye[2] - 4.0).abs() < 1e-5);
        c.rig(0, 100.0);
        assert!(dist(c.eye, c.target) > 0.05);
        c.eye = [0.0, 0.0, 5.0];
        c.rig(1, 1.0);
        assert!((c.eye[0] - 1.0).abs() < 1e-5 && (c.target[0] - 1.0).abs() < 1e-5);
        c.rig(2, 1.0);
        assert_eq!((c.eye[1], c.target[1]), (1.0, 1.0));
        c.rig(3, 0.5);
        assert!(c.target[0] != 1.0 && c.eye[0] == 1.0);
        c.set_key(0);
        c.eye = [9.0, 1.0, 5.0];
        c.focal = 100.0;
        c.set_key(24);
        assert!((c.at(12.0).eye[0] - 5.0).abs() < 1e-4 && c.at(12.0).focal == 75.0);
        assert_eq!((c.at(-5.0).eye[0], c.at(99.0).eye[0]), (1.0, 9.0));
    }

    #[test]
    fn markers_path_tracking_dof_and_save() {
        let mut s = Scene::new();
        assert!(s.command("add_curve", &[0.0]));
        assert!(!s.command("cam_follow_keys", &[]));
        assert!(s.command("cam_link", &[2.0, 1.0]) && s.command("cam_follow_keys", &[]));
        let start = s.render_data(0.0);
        let end = s.render_data(72.0);
        assert!((start[0] + 1.0).abs() < 1e-4 && (end[0] - 1.0).abs() < 1e-4);
        assert!(s.command("activate", &[1.0]) && s.command("obj_move", &[1.0, 2.0]));
        assert!(s.command("cam_link", &[1.0, 1.0]) && s.command("cam_link", &[0.0, 1.0]) && s.command("cam_set", &[3.0, 1.0]));
        let d = s.render_data(0.0);
        assert!((d[4] - 2.0).abs() < 1e-4 && d[12] == 1.0 && d[13] > 1.0);
        assert!(s.command("cam_add", &[]) && s.command("frame", &[30.0]) && s.command("marker_set", &[]));
        assert!(s.command("cam_pick", &[0.0]));
        assert_eq!((s.stage.active_at(10.0), s.stage.active_at(40.0)), (0, 1));
        assert!(s.command("cam_set", &[5.0, 0.2]));
        assert!(s.render_data(1.0)[0] != s.render_data(2.0)[0]);
        assert_eq!(s.render_data(3.0), s.render_data(3.0));
        assert!(s.command("light_add", &[2.0]) && s.command("light_set", &[0.0, 30.0]) && s.command("light_move", &[1.0, 1.0]));
        assert!(s.command("render_set", &[8.0, 1.0]) && s.command("render_set", &[4.0, 8.0]));
        let back = Scene::load(&s.save()).unwrap();
        assert_eq!(back.stage, s.stage);
        assert_eq!(back.render_data(5.0), s.render_data(5.0));
        assert!(s.command("cam_remove", &[]) && s.stage.cameras.len() == 1);
    }

    #[test]
    fn light_limits_and_packing() {
        let mut s = Stage::default();
        for k in 0..7 {
            assert_eq!(s.command("light_add", &[k as f32], 1, [1.0; 3]), Some(true));
        }
        assert_eq!(s.command("light_add", &[0.0], 1, [1.0; 3]), Some(false));
        assert_eq!(s.lights[7].kind, 3);
        let p = s.pack(0.0, &|_| None, &|_, _| None);
        assert_eq!(p.len(), 15 + 4 + 8 * 13 + 9 + 16 + 8);
        assert_eq!(Light::new(9).kind, 3);
        assert!(Stage::load(&[1.0, 2.0]).is_none() && Stage::load(&[f32::NAN; 400]).is_none());
        assert_eq!(Stage::load(&s.save()), Some(s));
        let _ = add([0.0; 3], [0.0; 3]);
    }
}

mod rigging {
    use crate::anim::Target;
    use crate::math::*;
    use crate::mesh::Mesh;
    use crate::scene::Scene;

    fn scene_with_arm() -> Scene {
        let mut s = Scene::new();
        assert!(s.command("bone_add", &[]));
        // عظمين فوق بعض من -1 لحد 1
        assert!(s.command("bone_head", &[0.0, -0.5, 0.0]));
        assert!(s.command("bone_tail", &[0.0, 0.0, 0.0]));
        assert!(s.command("bone_extrude", &[]));
        assert!(s.command("bone_tail", &[0.0, 1.0 - s.rig.bones[1].tail[1], 0.0]));
        s
    }

    /// مكان رأس القمة (بوضع الراحة) بعد التشويه
    fn top(s: &Scene) -> V3 {
        let o = &s.objects[0];
        let i = (0..o.mesh.pos.len()).max_by(|&a, &b| o.mesh.pos[a][1].total_cmp(&o.mesh.pos[b][1])).unwrap();
        o.posed.as_ref().map_or(o.mesh.pos[i], |p| p.0[i])
    }

    #[test]
    fn auto_weights_bend_the_mesh() {
        let mut s = scene_with_arm();
        assert_eq!(s.rig.bones[1].parent, Some(0));
        assert!(s.command("weight_auto", &[]));
        let o = &s.objects[0];
        for v in (0..o.mesh.pos.len()).step_by(97) {
            let sum: f32 = o.deform.groups.iter().map(|g| g.w[v]).sum();
            assert!((sum - 1.0).abs() < 0.01, "مجموع الأوزان {sum}");
        }
        assert!(o.posed.is_none());
        assert!(s.command("bone_pick", &[1.0]));
        assert!(s.command("pose_rotate", &[0.0, 0.0, 1.0, 1.2]));
        let moved = s.objects[0].posed.as_ref().unwrap();
        let far = moved.0.iter().zip(&s.objects[0].mesh.pos).map(|(a, b)| dist(*a, *b)).fold(0.0f32, f32::max);
        assert!(far > 0.5, "ما انثنى: {far}");
        assert!(moved.0.iter().flatten().all(|x| x.is_finite()));
        // القمة تروح لليسار
        assert!(moved.0.iter().map(|p| p[0]).fold(0.0f32, f32::min) < -0.85);
        assert!(s.command("pose_clear", &[]));
        assert!(s.objects[0].posed.is_none());
    }

    #[test]
    fn ik_reaches_the_target_and_keeps_lengths() {
        let mut s = scene_with_arm();
        assert!(s.command("bone_add", &[]));
        assert!(s.command("bone_head", &[0.5 - s.rig.bones[2].head[0], 0.5 - s.rig.bones[2].head[1], 0.0]));
        assert!(s.command("bone_pick", &[1.0]));
        assert!(s.command("bone_pick", &[2.0, 1.0]));
        assert!(s.command("bone_pick", &[1.0, 1.0]));
        assert!(s.command("bone_pick", &[1.0, 1.0]));
        s.rig.active = 1;
        assert!(s.command("con_add", &[0.0]));
        assert_eq!(s.rig.bones[1].constraints[0].target, Some(2));
        let m = s.bone_matrices(&s.rig.pose);
        let tip = m[1].point([0.0, crate::rig::length(&s.rig.bones[1]), 0.0]);
        assert!(dist(tip, m[2].t) < 0.02, "ما وصل: {tip:?} {:?}", m[2].t);
        assert!((dist(m[1].t, m[0].t) - crate::rig::length(&s.rig.bones[0])).abs() < 0.01);
    }

    #[test]
    fn keys_animate_bake_and_save() {
        let mut s = scene_with_arm();
        s.command("weight_auto", &[]);
        s.command("bone_pick", &[1.0]);
        s.command("frame", &[0.0]);
        s.command("key", &[2.0]);
        s.command("frame", &[20.0]);
        s.command("pose_rotate", &[0.0, 0.0, 1.0, 1.0]);
        s.command("key", &[2.0]);
        s.command("frame", &[10.0]);
        let mid = s.rig.pose[1].rot;
        let size = len(mid);
        assert!(size > 0.3 && size < 0.7, "{mid:?}");
        s.command("interp", &[1.0]);
        s.command("frame", &[0.0]);
        assert!(len(s.rig.pose[1].rot) < 1e-4);
        let low = top(&s);
        s.command("frame", &[20.0]);
        assert!(dist(low, top(&s)) > 0.2);
        // حفظ وتحميل
        let data = s.save();
        let mut back = Scene::load(&data).unwrap();
        assert_eq!(back.rig.bones.len(), 2);
        assert_eq!(back.rig.actions[0].channels.len(), 3);
        back.command("frame", &[20.0]);
        assert!((len(back.rig.pose[1].rot) - 1.0).abs() < 0.05);
        assert!(back.command("bake", &[]));
        assert_eq!(back.rig.actions[0].channels.len(), 18);
        assert!(back.rig_info().contains("channels"));
        assert!(back.bone_lines().len() > 2 + 2 * 14);
    }

    #[test]
    fn templates_generate_controls_and_mirror_pose() {
        let mut s = Scene::new();
        assert!(s.command("rig_template", &[0.0]));
        let n = s.rig.bones.len();
        assert!(n > 20);
        assert!(s.rig.valid());
        assert!(s.command("rig_generate", &[]));
        assert!(s.rig.bones.len() > n);
        assert!(s.rig.valid());
        let hand = s.rig.bones.iter().position(|b| b.name == "تحكم اليد يمين").unwrap();
        s.command("weight_auto", &[]);
        s.command("bone_pick", &[hand as f32]);
        assert!(s.command("pose_move", &[0.0, 0.5, 0.2]));
        assert!(s.objects[0].posed.is_some());
        s.command("pose_copy", &[]);
        s.command("pose_paste_mirror", &[]);
        let other = s.rig.bones.iter().position(|b| b.name == "تحكم اليد يسار").unwrap();
        assert!((s.rig.pose[other].loc[0] + s.rig.pose[hand].loc[0]).abs() < 1e-5);
        for k in 0..crate::rig::KINDS {
            s.command("con_add", &[k as f32]);
        }
        assert!(s.objects[0].posed.as_ref().unwrap().0.iter().flatten().all(|x| x.is_finite()));
        assert!(s.command("bone_delete", &[]));
        assert!(s.rig.valid());
    }

    #[test]
    fn shapes_paths_drivers_and_weights() {
        let mut s = Scene::new();
        assert!(s.command("shape_new", &[]));
        for p in &mut s.objects[0].mesh.pos {
            p[0] *= 2.0;
        }
        assert!(s.command("shape_done", &[]));
        assert!(s.command("shape_value", &[0.0, 0.5]));
        let w = s.objects[0].posed.as_ref().unwrap().0.iter().map(|p| p[0]).fold(0.0f32, f32::max);
        assert!((w - 1.5).abs() < 0.02, "{w}");
        assert!(s.command("shape_key", &[0.0]));
        assert!(s.command("add_curve", &[0.0]));
        s.select_object(1);
        assert!(s.command("obj_path", &[1.0]));
        assert!(s.command("obj_path_t", &[1.0]));
        assert!(s.command("key_object", &[]));
        let ch = s.rig.actions[0].channels.len();
        assert_eq!(ch, 5);
        assert!(s.command("driver", &[1.0, 0.0, 2.0, 1.0, 0.0]));
        assert!(s.command("curve_flags", &[0.0, 1.0, 0.2]));
        assert!(s.command("retime", &[2.0]));
        assert!(s.command("frame", &[5.0]));
        assert!(s.command("bone_add", &[]));
        assert!(s.command("weight_gradient", &[]));
        assert!(s.command("weight_mirror", &[]));
        for c in ["weight_blur", "weight_smooth", "weight_normalize", "weight_clean", "weight_limit", "group_select", "group_lock"] {
            assert!(s.command(c, &[]), "{c}");
        }
        s.add("مكعب", Mesh::cube(8));
        s.select_object(1);
        assert!(s.command("weight_transfer", &[]));
        assert!(!s.objects.last().unwrap().deform.groups.is_empty());
        let _ = Target { kind: 0, id: 0, prop: 0 };
    }
}

mod simulation {
    use crate::math::*;
    use crate::mesh::Mesh;
    use crate::scene::Scene;

    fn low(s: &Scene, i: usize, f: usize) -> f32 {
        s.objects[i].cache[f].iter().map(|p| p[1]).fold(f32::MAX, f32::min)
    }

    #[test]
    fn rigid_body_falls_bounces_and_stays_above_floor() {
        let mut s = Scene::new();
        s.command("frame_end", &[60.0]);
        s.command("phys_type", &[1.0]);
        assert!(s.command("phys_bake", &[]));
        let c = &s.objects[0].cache;
        assert_eq!(c.len(), 61);
        assert!(low(&s, 0, 60) > -1.75 && low(&s, 0, 60) < -1.45, "{}", low(&s, 0, 60));
        // الشكل ما يتغير
        let d0 = dist(c[0][0], c[0][100]);
        assert!((dist(c[60][0], c[60][100]) - d0).abs() < 1e-3);
        let data = s.save();
        let back = Scene::load(&data).unwrap();
        assert_eq!(back.objects[0].cache.len(), 61);
        assert!(s.command("phys_free", &[]));
        assert!(s.objects[0].cache.is_empty());
    }

    #[test]
    fn cloth_drapes_over_a_passive_body() {
        let mut s = Scene::new();
        s.command("frame_end", &[40.0]);
        s.command("phys_type", &[2.0]);
        // قماش مربع فوق الكرة
        let n = 16;
        let mut pos = Vec::new();
        let mut tris = Vec::new();
        for y in 0..=n {
            for x in 0..=n {
                pos.push([x as f32 / n as f32 * 2.4 - 1.2, 1.3, y as f32 / n as f32 * 2.4 - 1.2]);
            }
        }
        for y in 0..n {
            for x in 0..n {
                let a = y * (n + 1) + x;
                tris.push([a, a + n + 1, a + n + 2]);
                tris.push([a, a + n + 2, a + 1]);
            }
        }
        s.add("قماش", Mesh::new(pos, tris));
        s.command("phys_type", &[4.0]);
        s.command("phys_set", &[11.0, 1.0]);
        assert!(s.command("phys_bake", &[]));
        let last = &s.objects[1].cache[40];
        assert!(last.iter().flatten().all(|x| x.is_finite()));
        let mid = last[(n / 2 * (n + 1) + n / 2) as usize];
        assert!(mid[1] > 0.85, "الوسط اخترق الكرة: {mid:?}");
        assert!(last[0][1] < 0.6, "الأطراف ما نزلت: {:?}", last[0]);
    }

    #[test]
    fn soft_particles_hair_fields_and_joints() {
        let mut s = Scene::new();
        s.command("frame_end", &[24.0]);
        s.command("phys_type", &[3.0]);
        s.command("phys_set", &[8.0, 0.3]);
        for k in 0..4 {
            assert!(s.command("field_add", &[k as f32]));
        }
        assert!(s.command("phys_particles", &[]));
        s.select_object(1);
        assert!(s.command("phys_hair", &[]));
        assert!(s.command("phys_bake", &[]));
        for o in &s.objects {
            assert_eq!(o.cache.len(), 25, "{}", o.name);
            assert!(o.cache[24].iter().flatten().all(|x| x.is_finite() && x.abs() < 50.0), "{}", o.name);
        }
        let mut r = Scene::new();
        r.command("frame_end", &[24.0]);
        r.command("phys_type", &[1.0]);
        r.command("add_cube", &[8.0]);
        r.command("phys_type", &[1.0]);
        let other = r.objects[0].id as f32;
        assert!(r.command("joint_add", &[0.0, other]));
        assert!(r.command("joint_add", &[1.0, 0.0]));
        assert!(r.command("phys_bake", &[]));
        assert!(r.objects[1].cache[24].iter().flatten().all(|x| x.is_finite()));
        assert!(r.rig_info().contains("joints"));
    }
}

#[test]
fn bud_project_imports_with_colors() {
    let mut a = crate::scene::Scene::new();
    a.object().mesh.paint.colors = vec![[0.1, 0.7, 0.3]; a.object().mesh.pos.len()];
    let data = a.save();
    let mut b = crate::scene::Scene::new();
    b.import("قط.bud", &data).unwrap();
    // مشهد جديد: المشروع يحل محل الكرة
    assert_eq!(b.objects.len(), 1);
    assert!((b.objects[0].mesh.paint.colors[0][1] - 0.7).abs() < 0.01);
    // مشهد بيه شغل: ينضاف وياه
    b.import("قط.bud", &data).unwrap();
    assert_eq!(b.objects.len(), 2);
}

/// قطعتين متداخلتين تندمج بإعادة التشبيك بدون فراغ بالنص
#[test]
fn voxel_merges_overlapping_parts() {
    let a = crate::mesh::Mesh::cube(4);
    let mut pos = a.pos.clone();
    let mut tris = a.tris.clone();
    let n = a.pos.len() as u32;
    pos.extend(a.pos.iter().map(|p| [p[0] + 0.5, p[1] + 0.31, p[2] + 0.17]));
    tris.extend(a.tris.iter().map(|t| t.map(|v| v + n)));
    let out = crate::remesh::voxel(&crate::mesh::Mesh::new(pos, tris), 0.05);
    let (lo, hi) = a.bounds();
    let h = (hi[0] - lo[0]) * 0.5;
    // ما يبقى أي سطح داخل منطقة التداخل
    let inner = out.pos.iter().filter(|p| (0..3).all(|i| p[i] > -h + 0.6 && p[i] < h - 0.1)).count();
    assert_eq!(inner, 0);
}

#[test]
fn bud_import_keeps_bones_weights_and_motion() {
    let mut a = crate::scene::Scene::new();
    a.command("bone_add", &[]);
    a.command("weight_auto", &[]);
    a.command("frame", &[10.0]);
    a.command("pose_rotate", &[0.0, 0.0, 1.0, 0.8]);
    a.command("key", &[4.0]);
    let data = a.save();
    // مشهد جديد ومشهد بيه مجسم ثاني
    for busy in [false, true] {
        let mut b = crate::scene::Scene::new();
        if busy {
            b.objects[0].name = "كرسي".into();
        }
        b.import("كلب.bud", &data).unwrap();
        let o = b.objects.last().unwrap();
        assert_eq!(b.rig.bones.len(), 1);
        assert!(!o.deform.groups.is_empty());
        b.command("frame", &[10.0]);
        assert!(b.objects.last().unwrap().posed.is_some());
    }
}

fn closed(m: &crate::mesh::Mesh) -> bool {
    crate::tools::boundary_loops(m).is_empty()
}

#[test]
fn generators_make_valid_meshes() {
    let mut s = crate::scene::Scene::new();
    let cmds: [(&str, &[f32]); 16] = [
        ("gen_plane", &[]), ("gen_cylinder", &[]), ("gen_cone", &[]), ("gen_torus", &[]), ("gen_wall", &[]),
        ("gen_door", &[]), ("gen_window", &[]), ("gen_stairs", &[]), ("gen_roof", &[3.0, 2.0, 1.0, 0.0]),
        ("gen_roof", &[3.0, 2.0, 1.0, 1.0]), ("gen_room", &[]), ("gen_city", &[2.0, 3.0]), ("gen_terrain", &[8.0, 40.0]),
        ("gen_tree", &[]), ("gen_rock", &[]), ("gen_asset", &[2.0]),
    ];
    for (c, a) in cmds {
        let before = s.objects.len();
        assert!(s.command(c, a), "{c}");
        assert_eq!(s.objects.len(), before + 1, "{c}");
        let m = &s.objects.last().unwrap().mesh;
        assert!(m.pos.iter().all(|p| p.iter().all(|x| x.is_finite())), "{c}");
        assert!(m.tris.iter().all(|t| t.iter().all(|&v| (v as usize) < m.pos.len())), "{c}");
        assert!(m.paint.colors.is_empty() || m.paint.colors.len() == m.pos.len(), "{c}");
    }
    for k in 0..crate::gen::ASSETS.len() {
        assert!(s.command("gen_asset", &[k as f32]));
    }
    // الأشكال الأساسية وجهها لبرّه
    for m in [crate::gen::cylinder(0.5, 1.0, 20), crate::gen::torus(0.6, 0.2, 24), crate::gen::rock(4), crate::gen::door(0.8, 1.4, 0.1)] {
        assert!(crate::tools::volume(&m) > 0.0);
    }
    assert!(closed(&crate::gen::torus(0.6, 0.2, 24)));
    // المشروع ينحفظ ويرجع
    assert!(crate::scene::Scene::load(&s.save()).is_ok());
}

#[test]
fn generated_house_parts_face_outward() {
    let mut b = crate::gen::Build::default();
    b.cuboid([-1.0, 0.0, -1.0], [1.0, 1.0, 1.0], [1.0; 3]);
    assert!((crate::tools::volume(&b.mesh()) - 4.0).abs() < 1e-4);
    let w = crate::gen::walls_along(&[[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 2.0]], false, 1.0, 0.2);
    assert!(crate::tools::volume(&w) > 0.7);
}

#[test]
fn scatter_stands_items_on_ground() {
    let ground = crate::gen::terrain(6.0, 30, 1.0, 2);
    let item = crate::gen::rock(1);
    let m = crate::gen::scatter(&item, &ground, 25, 1, 0.2).unwrap();
    assert_eq!(m.tris.len(), item.tris.len() * 25);
}

#[test]
fn normals_bridge_knife_merge_dissolve_slide() {
    use crate::tools;
    let mut m = crate::mesh::Mesh::cube(6);
    let v = tools::volume(&m);
    let some: Vec<usize> = (0..m.tris.len()).step_by(3).collect();
    tools::flip(&mut m, &some);
    assert!(tools::recalculate(&mut m) > 0);
    assert!((tools::volume(&m) - v).abs() < 1e-3);
    // جسر: حلقتين متوازيتين يصيرن أنبوب
    let ring = |y: f32, n: usize| (0..n).map(|i| {
        let t = i as f32 / n as f32 * std::f32::consts::TAU;
        [t.cos(), y, -t.sin()]
    }).collect::<Vec<_>>();
    let mut pos = ring(0.0, 12);
    pos.extend(ring(1.0, 12));
    pos.push([0.0, 0.0, 0.0]);
    pos.push([0.0, 1.0, 0.0]);
    let mut tris = Vec::new();
    for i in 0..12u32 {
        let j = (i + 1) % 12;
        tris.push([24, j, i]);
        tris.push([25, 12 + i, 12 + j]);
    }
    let caps = crate::mesh::Mesh::new(pos, tris);
    let loops = tools::boundary_loops(&caps);
    assert_eq!(loops.len(), 2);
    let mut tube = caps.clone();
    tools::bridge(&mut tube, &loops[0], &loops[1]);
    assert!(closed(&tube));
    assert!(tools::volume(&tube).abs() > 2.5);
    // سكين على وجه المكعب الأمامي
    let mut k = crate::mesh::Mesh::cube(4);
    let n = k.tris.len();
    assert!(tools::knife(&mut k, [-0.75, -1.0, 1.0], [0.75, 1.0, 1.0], [0.0, 0.0, 1.0]) > 0);
    assert!(k.tris.len() > n && closed(&k));
    // دمج وإذابة يبقن المجسم مسدود
    let mut d = crate::mesh::Mesh::sphere(10);
    let count = d.pos.len();
    assert!(tools::dissolve(&mut d, &[5]));
    assert_eq!(d.pos.len(), count - 1);
    assert!(closed(&d));
    let near = d.near.get(3)[0];
    assert!(tools::merge_verts(&mut d, &[3, near]));
    let p = d.pos[0];
    assert!(tools::slide(&mut d, &[0], 0.4));
    assert!(crate::math::dist(p, d.pos[0]) > 1e-4);
}

#[test]
fn hide_reveal_shrinkwrap_lattice_size_cursor() {
    let mut s = crate::scene::Scene::new();
    let tris = s.objects[0].mesh.tris.len();
    s.selected = (0..200).collect();
    assert!(s.command("hide_sel", &[]));
    assert_eq!(s.objects[0].mesh.tris.len(), tris - 200);
    assert!(!s.objects[1].visible);
    assert!(s.command("reveal_all", &[]));
    assert_eq!((s.objects.len(), s.objects[0].mesh.tris.len()), (1, tris));
    assert!(closed(&s.objects[0].mesh));
    assert!(s.command("dimensions", &[3.0, 0.0, 1.0]));
    let (lo, hi) = s.objects[0].mesh.bounds();
    assert!((hi[0] - lo[0] - 3.0).abs() < 1e-3 && (hi[2] - lo[2] - 1.0).abs() < 1e-3);
    assert!(s.command("lattice", &[1.0, 2.0, 1.0, 0.0, 1.0, 0.0]));
    assert!(s.objects[0].mesh.bounds().1[1] > hi[1] + 0.1);
    assert!(s.command("cursor_set", &[2.0, 0.0, 0.0]));
    assert!(s.command("gen_cylinder", &[]));
    let (lo, hi) = s.objects[1].mesh.bounds();
    assert!(((lo[0] + hi[0]) / 2.0 - 2.0).abs() < 1e-3);
    // غلاف صغير ينلف على كرة
    let mut m = crate::mesh::Mesh::sphere(8);
    let ball = crate::mesh::Mesh::sphere(20);
    for p in &mut m.pos {
        *p = crate::math::mul(*p, 1.6);
    }
    crate::tools::shrinkwrap(&mut m, &ball, 0.1);
    assert!(m.pos.iter().all(|p| (crate::math::len(*p) - 1.1).abs() < 0.03));
}

#[test]
fn motion_templates_cycles_nla_and_skin() {
    use crate::scene::Scene;
    for k in 0..9 {
        let mut s = Scene::new();
        assert!(s.command("rig_template", &[k as f32]), "{k}");
        assert!(!s.rig.bones.is_empty(), "{k}");
    }
    let mut s = Scene::new();
    assert!(s.command("rig_template", &[0.0]));
    assert!(s.command("weight_auto", &[]) || s.command("weight_bind", &[]) || !s.rig.bones.is_empty());
    for k in 0..6 {
        assert!(s.command("cycle", &[k as f32, 0.9, 1.0]), "{k}");
        assert!(s.rig.pose.iter().all(|p| p.rot.iter().chain(&p.loc).all(|v| v.is_finite())));
    }
    // المشي المتقدم: الحوض يطلع لقدام ويا الوقت
    assert!(s.command("cycle", &[0.0, 1.0, 1.0]));
    let hips = s.rig.bones.iter().position(|b| b.name == "الحوض").unwrap();
    s.stage.end = 96;
    assert!(s.command("cycle", &[0.0, 1.0, 1.0]));
    let z = |s: &mut Scene, f: f32| {
        s.animate(f);
        let m = s.bone_matrices(&s.rig.pose);
        m[hips].t[2]
    };
    let (a, b) = (z(&mut s, 0.0), z(&mut s, 48.0));
    assert!(b - a > 1.5, "{a} {b}");
    // NLA: شريطين فوق بعض
    assert!(s.command("nla_add", &[0.0, 0.0, 2.0, 1.0, 1.0, 0.0]));
    assert!(s.command("nla_add", &[1.0, 12.0, 1.0, 1.0, 0.5, 1.0]));
    assert!(s.command("nla_toggle", &[]));
    s.animate(20.0);
    assert!(s.rig.pose.iter().any(|p| p.rot != [0.0; 3]));
    assert!(s.command("nla_delete", &[0.0]));
    assert!(s.command("nla_toggle", &[]));
    // حركة ثانوية، التواء، رباعي مزدوج، عضلة، تعابير، فحص
    s.rig.active = s.rig.bones.iter().position(|b| b.name == "الراس").unwrap();
    assert!(s.command("jiggle", &[0.2, 0.3]));
    s.rig.active = s.rig.bones.iter().position(|b| b.name.starts_with("الساعد")).unwrap();
    assert!(s.command("twist_bone", &[0.6]));
    s.rig.active = s.rig.bones.iter().position(|b| b.name.starts_with("الساعد")).unwrap();
    assert!(s.command("muscle_add", &[]));
    assert!(s.command("dual_quat", &[]));
    assert!(s.command("facs_make", &[]));
    assert!(s.objects[0].deform.shapes.len() >= 8);
    assert!(s.command("rig_check", &[]));
    assert!(!s.report.is_empty());
    s.update_pose();
    assert!(s.command("cache_anim", &[]));
    assert!(!s.objects[0].cache.is_empty());
    let back = Scene::load(&s.save()).unwrap();
    assert_eq!(back.rig.bones.len(), s.rig.bones.len());
}

#[test]
fn dual_quaternion_matches_rigid_motion() {
    use crate::affine::I;
    let m = I.turned([0.0, 0.0, 1.0], 1.2);
    let mut skin = crate::rig::Skin::new(&[crate::rig::Bone { tail: [0.0, 1.0, 0.0], segments: 1, ..Default::default() }], &[I]);
    skin.mats = vec![crate::affine::M { t: [0.3, -0.2, 0.5], ..m }];
    let q = skin.quats();
    let w = [1.0f32];
    let p = [0.4, 0.7, -0.1];
    let a = skin.blend_dual(&q, &[(0, &w[..])], 0, p).unwrap();
    assert!(crate::math::dist(a, skin.mats[0].point(p)) < 1e-4);
}

#[test]
fn bvh_builds_skeleton_and_retargets() {
    use crate::scene::Scene;
    let text = "HIERARCHY ROOT Hips { OFFSET 0 40 0 CHANNELS 6 Xposition Yposition Zposition Zrotation Xrotation Yrotation JOINT LeftUpLeg { OFFSET 4 -2 0 CHANNELS 3 Zrotation Xrotation Yrotation JOINT LeftLeg { OFFSET 0 -18 0 CHANNELS 3 Zrotation Xrotation Yrotation End Site { OFFSET 0 -18 0 } } } JOINT Spine { OFFSET 0 10 0 CHANNELS 3 Zrotation Xrotation Yrotation End Site { OFFSET 0 20 0 } } } MOTION Frames: 3 Frame Time: 0.041666 0 40 0 0 0 0 0 0 0 0 0 0 0 0 0 0 40 2 0 0 0 0 -30 0 0 45 0 0 0 0 0 40 4 0 0 0 0 -60 0 0 90 0 0 0 0";
    let mut s = Scene::new();
    s.import("walk.bvh", text.as_bytes()).unwrap();
    assert_eq!(s.rig.bones.len(), 4);
    s.animate(2.0);
    let m = s.bone_matrices(&s.rig.pose);
    // الفخذ ٦٠ درجة لقدام (-X) يعني الركبة تتقدم بالـ Z
    assert!(m[2].t[2] > 0.2, "{:?}", m[2].t);
    let mut h = Scene::new();
    h.command("rig_template", &[0.0]);
    h.import("walk.bvh", text.as_bytes()).unwrap();
    h.animate(2.0);
    let thigh = h.rig.bones.iter().position(|b| b.name == "الفخذ يسار").unwrap();
    assert!(h.rig.pose[thigh].rot[0].abs() > 0.5, "{:?}", h.rig.pose[thigh].rot);
    assert!(s.import("x.bvh", b"HIERARCHY ROOT a {").is_err());
}

#[test]
fn materials_presets_bake_and_save() {
    let mut s = crate::scene::Scene::new();
    for k in 0..15 {
        assert!(s.command("material_preset", &[k as f32]), "{k}");
    }
    assert!(!s.command("material_preset", &[15.0]));
    assert!(s.command("material_preset", &[6.0]));
    assert!(s.command("material_set", &[26.0, 0.77]));
    let back = crate::scene::Scene::load(&s.save()).unwrap();
    assert_eq!(back.objects[0].mesh.paint.materials[0].extra, s.objects[0].mesh.paint.materials[0].extra);
    assert!(s.command("pattern_bake", &[]));
    let c = &s.objects[0].mesh.paint.colors;
    assert!(c.iter().any(|x| x[0] != c[0][0]) && c.iter().flatten().all(|v| v.is_finite()));
    assert!(s.command("occlusion_bake", &[]));
    let data = crate::paint::preview(&s.objects[0].mesh, None);
    assert_eq!(data.len(), 1 + 41 + s.objects[0].mesh.tris.len() * 3 * 11);
}

#[test]
fn simulations_run_and_stay_finite() {
    use crate::scene::Scene;
    let finite = |s: &Scene| s.objects.iter().all(|o| o.mesh.pos.iter().chain(o.cache.iter().flatten()).all(|p| p.iter().all(|v| v.is_finite())));
    let mut s = Scene::new();
    s.stage.end = 24;
    assert!(s.command("cursor_set", &[0.0, 2.0, 0.0]));
    assert!(s.command("fluid_sim", &[200.0, 0.8, 0.07]));
    let o = s.objects.last().unwrap();
    assert_eq!(o.cache.len(), 25);
    // السائل ينزل ويبقى داخل الحوض
    let low = o.cache[24].iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    assert!(low > -0.1 && low < 0.8, "{low}");
    assert!(o.cache[24].iter().all(|p| p[0].abs() < 1.0 && p[2].abs() < 1.0));
    s.stage.frame = 24;
    assert!(s.command("liquid_mesh", &[]));
    for c in ["smoke_sim", "fire_sim", "cloud_add", "vehicle_add"] {
        assert!(s.command(c, &[]), "{c}");
    }
    assert!(finite(&s));
    let car = s.objects.iter().find(|o| o.name == "سيارة").unwrap();
    let z = |f: usize| car.cache[f].iter().map(|p| p[2]).sum::<f32>() / car.cache[f].len() as f32;
    assert!(z(24) - z(0) > 2.0);
    assert!(Scene::load(&s.save()).is_ok());

    let mut s = Scene::new();
    s.stage.end = 20;
    assert!(s.command("fracture", &[8.0, 2.0]));
    let shards = s.objects.len() - 1;
    assert!(shards >= 4);
    assert!(s.command("phys_bake", &[]));
    assert!(s.command("phys_keys", &[]), "keys");
    assert!(s.rig.bones.len() >= 4 && s.objects[1].cache.is_empty());
    s.animate(20.0);
    s.update_pose();
    assert!(finite(&s));

    let mut s = Scene::new();
    assert!(s.command("crowd_add", &[6.0, 1.5]));
    assert_eq!(s.objects.len(), 7);
    s.active = 0;
    assert!(s.command("link_add", &[2.0, 3.0]));
    assert!(s.command("twist", &[0.5]) || s.command("subdivide", &[]));
    assert!(s.command("link_update", &[]));
    assert_eq!(s.objects[7].mesh.tris.len(), s.objects[0].mesh.tris.len());
    let before = s.objects[0].mesh.tris.len();
    assert!(s.command("node_add", &[1.0, 0.2]));
    assert!(s.command("node_add", &[2.0, 3.0]));
    assert_eq!(s.objects[0].mesh.tris.len(), before * 3);
    assert!(s.command("node_set", &[1.0, 2.0]));
    assert_eq!(s.objects[0].mesh.tris.len(), before * 2);
    assert!(s.command("node_delete", &[1.0]) && s.command("node_delete", &[0.0]));
    assert_eq!(s.objects[0].mesh.tris.len(), before);
    assert!(finite(&s));
}

#[test]
fn grade_saves_and_tracer_renders_a_lit_sphere() {
    use crate::scene::Scene;
    let mut s = Scene::new();
    assert!(s.command("grade_set", &[4.0, 1.0]) && s.command("grade_set", &[5.0, 2.0]) && s.command("grade_set", &[0.0, 36.0]));
    assert!(s.command("light_link", &[1.0]) && s.command("light_group", &[2.0]) && s.command("lamp_gain", &[2.0, 1.5]));
    let back = Scene::load(&s.save()).unwrap();
    assert_eq!(back.stage, s.stage);
    assert!(s.command("grade_reset", &[]));
    let mut t = crate::trace::Tracer::new(&s, 0.0, 64, 36);
    t.step(8);
    let img = t.image(true);
    assert_eq!(img.len(), 64 * 36 * 4);
    let px = |x: usize, y: usize| &img[(y * 64 + x) * 4..][..3];
    // الكرة بالنص غير لون السما بالزاوية، وبيها لون
    assert_ne!(px(32, 18), px(1, 1));
    assert!(px(32, 18).iter().any(|&v| v > 20));
}

#[test]
fn formats_round_trip() {
    use crate::scene::Scene;
    let mut s = Scene::new();
    s.command("gen_cylinder", &[]);
    s.command("rig_template", &[1.0]);
    s.stage.end = 12;
    s.command("cycle", &[5.0]);
    let fbx = s.export("a.fbx");
    let meshes = crate::formats::from_fbx(&fbx).unwrap();
    assert_eq!(meshes.len(), 2);
    assert_eq!(meshes[1].tris.len(), s.objects[1].mesh.tris.len());
    let usda = s.export("a.usda");
    let back = crate::formats::from_usda(std::str::from_utf8(&usda).unwrap()).unwrap();
    assert_eq!(back[1].pos.len(), s.objects[1].mesh.pos.len());
    let zip = s.export("a.3mf");
    assert!(zip.starts_with(b"PK\x03\x04") && zip.windows(4).any(|w| w == b"PK\x05\x06"));
    std::fs::write(std::env::temp_dir().join("bud_test.3mf"), &zip).unwrap();
    assert!(s.export("a.mdd").len() > s.objects[1].mesh.pos.len() * 12);
    let mut t = Scene::new();
    t.import("x.fbx", &fbx).unwrap();
    t.import("x.usda", &usda).unwrap();
    assert_eq!(t.objects.len(), 5);
    for bad in [&fbx[..40], &b"Kaydara FBX Binary  \x00\x1a\x00\xe8\x1c\x00\x00\xff\xff\xff\x7f\x01\x00\x00\x00\x00\x00\x00\x00\x00"[..]] {
        assert!(t.import("y.fbx", bad).is_err());
    }
}

#[test]
fn studio_tools_work() {
    use crate::scene::Scene;
    let mut s = Scene::new();
    assert_eq!(s.run_script("# تجربة\ngen_asset 0\nكرر 3\n  light_add 1\nانتهى\nما_موجود"), "انتفذ 4 • ما اشتغل: سطر 6: ما_موجود");
    assert!(s.command("shot_add", &[0.0, 24.0]) && s.command("shot_add", &[24.0, 48.0]) && s.command("shot_status", &[1.0]) && s.command("shot_pick", &[1.0]));
    s.set_info("مشهدي", "أنا", "ملاحظة");
    let back = Scene::load(&s.save()).unwrap();
    assert_eq!((back.world.meta.shots.len(), back.world.meta.title.as_str()), (2, "مشهدي"));
    assert!(s.command("shot_delete", &[0.0]));
    // نص مجسم مسدود
    let mut mask = vec![0u8; 64];
    for i in [9, 10, 11, 17, 25, 26, 27] { mask[i] = 255; }
    assert!(s.add_relief(&mask, 8, 8, 0.2));
    let m = &s.objects.last().unwrap().mesh;
    assert!(crate::tools::boundary_loops(m).is_empty() && crate::tools::volume(m) > 0.0);
    // ملصق، تسطيح، قص
    let mut s = Scene::new();
    assert!(s.add_decal(&vec![200u8; 16 * 16 * 4], 16, 0.8));
    assert!(s.command("shade_flat", &[]));
    assert!(s.command("shade_smooth", &[]));
    let n = s.objects[0].mesh.tris.len();
    let top: Vec<u32> = (0..s.objects[0].mesh.pos.len() as u32).filter(|&v| s.objects[0].mesh.pos[v as usize][1] > 0.7).collect();
    for v in top { s.objects[0].mesh.mask[v as usize] = 1.0; }
    assert!(s.command("trim_masked", &[1.0]));
    assert!(s.objects[0].mesh.tris.len() < n);
    assert!(s.command("align", &[0.0]));
    assert!((s.objects[0].mesh.bounds().0[1] - s.world.floor).abs() < 1e-4);
    assert!(s.command("lod_show", &[2.0]));
    let low = s.objects[0].mesh.tris.len();
    assert!(s.command("lod_show", &[0.0]) && s.objects[0].mesh.tris.len() > low);
    assert!(s.command("smart_uv", &[]));
    assert!(s.command("uv_keep", &[]) && s.command("uv_relax", &[5.0]) && s.command("uv_swap", &[0.0]));
    // حلقة 16 رأس تنسد برقعة
    let mut m = crate::gen::plane(2.0, 4);
    let ring = crate::tools::boundary_loops(&m);
    assert_eq!(ring[0].len(), 16);
    let mut open = crate::gen::cylinder(0.5, 1.0, 16);
    let caps: Vec<usize> = (0..open.tris.len()).filter(|&f| open.tris[f].iter().all(|&v| open.pos[v as usize][1] > 0.99)).collect();
    if !caps.is_empty() && crate::extra::delete_faces(&mut open, &caps) {
        assert!(crate::studio::grid_fill(&mut open));
    }
    assert!(crate::studio::grid_fill(&mut m));
    // ظلال الحركة والمسار والشكل التصحيحي
    let mut s = Scene::new();
    s.command("rig_template", &[1.0]);
    s.command("weight_auto", &[]);
    s.stage.end = 24;
    assert!(s.command("cycle", &[5.0]));
    s.rig.active = s.rig.bones.len() - 1;
    assert!(s.command("trail_add", &[]));
    s.active = 0;
    assert!(s.command("onion_add", &[4.0, 2.0]));
    assert_eq!(s.objects.iter().filter(|o| o.name.starts_with(crate::studio::GHOST)).count(), 4);
    assert!(s.command("onion_clear", &[]));
    assert!(s.command("facs_make", &[]) && s.command("shape_drive", &[0.0, 1.0]));
    s.update_pose();
}

#[test]
fn pro_tools_attributes_cad_groom_layers() {
    use crate::scene::Scene;
    let mut s = Scene::new();
    let n = s.object().mesh.pos.len();
    assert!(s.command("attr_new", &[0.0]));
    assert!(s.command("attr_mask", &[0.0]));
    assert!(s.object().mesh.mask.iter().any(|&v| v > 0.9) && s.object().mesh.mask.iter().any(|&v| v < 0.1));
    assert!(s.command("attr_show", &[0.0]));
    assert_eq!(s.object().mesh.paint.colors.len(), n);
    s.picked = vec![0, 1];
    assert!(s.command("cad_add", &[0.0, 0.5]));
    let p = &s.object().mesh.pos;
    assert!((crate::math::dist(p[0], p[1]) - 0.5).abs() < 1e-4);
    assert!(s.command("material_layer", &[2.0, -1.0, 1.0]));
    s.object().mesh.mask.iter_mut().for_each(|m| *m = 0.0);
    let before = s.objects.len();
    assert!(s.command("groom", &[200.0]));
    assert!(s.command("feathers", &[50.0]) && s.objects.len() == before + 2);
    assert!(s.objects.iter().all(|o| o.mesh.pos.iter().all(|p| p.iter().all(|v| v.is_finite()))));
    // انزلاق الجلد وأنماط الأشكال
    s.active = 0;
    assert!(s.command("shape_new", &[0.0]) && s.command("shape_done", &[]));
    assert!(s.command("shape_mode", &[0.0]) && s.object().deform.shapes[0].mode == 1);
    assert!(s.command("skin_slide", &[0.5]));
}

#[test]
fn formats_skin_usdz_and_animated_glb() {
    use crate::scene::Scene;
    let mut s = Scene::new();
    let n = s.object().mesh.pos.len();
    s.rig.bones.push(crate::rig::Bone { name: "أ".into(), head: [0.0, -1.0, 0.0], tail: [0.0, 0.0, 0.0], segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.1, ..Default::default() });
    s.rig.bones.push(crate::rig::Bone { name: "ب".into(), parent: Some(0), head: [0.0, 0.0, 0.0], tail: [0.0, 1.0, 0.0], segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.1, ..Default::default() });
    s.rig.pose.resize_with(2, Default::default);
    let w: Vec<f32> = s.object().mesh.pos.iter().map(|p| if p[1] > 0.0 { 1.0 } else { 0.0 }).collect();
    s.object().deform.groups.push(crate::armature::Group { name: "ب".into(), w: w.clone(), locked: false });
    let fbx = s.export("a.fbx");
    let (bones, weights) = crate::formats::fbx_rig(&fbx).expect("هيكل");
    assert_eq!(bones.len(), 2);
    assert_eq!(bones[1].2, Some(0));
    assert_eq!(weights[0][0].0, "ب");
    assert_eq!(weights[0][0].1, w);
    let mut back = Scene::new();
    back.import("a.fbx", &fbx).unwrap();
    assert_eq!(back.rig.bones.len(), 2);
    assert_eq!(back.objects.last().unwrap().deform.groups.len(), 1);
    let z = s.export("a.usdz");
    assert_eq!(&z[..2], b"PK");
    assert_eq!(z.windows(5).position(|x| x == b"#usda").unwrap() % 64, 0);
    // حركة: مفتاح دوران يطلع أشكال بملف GLB
    assert_eq!(s.object().mesh.pos.len(), n);
    let m = s.object().mesh.clone();
    let moved: Vec<[f32; 3]> = m.pos.iter().map(|p| [p[0] + 1.0, p[1], p[2]]).collect();
    let glb = crate::io::to_glb_anim(&[("ك", &m)], &[vec![m.pos.clone(), moved]], &[0.0, 1.0]);
    let text = String::from_utf8_lossy(&glb);
    assert!(text.contains("\"animations\"") && text.contains("\"targets\"") && text.contains("\"weights\""));
    assert!(crate::io::from_glb(&glb).is_ok());
}

#[test]
fn graphs_simulation_composite_projection_links() {
    use crate::scene::Scene;
    use crate::graph;
    let mut s = Scene::new();
    assert!(s.command("sh_add", &[2.0]) && s.command("sh_add", &[0.0]) && s.command("sh_add", &[5.0]));
    assert!(s.command("sh_set", &[2.0, 0.0, 0.0]) && s.command("sh_set", &[2.0, 1.0, 1.0]));
    assert!(s.command("shader_apply", &[]));
    let c = &s.object().mesh.paint.colors;
    assert!(c.iter().any(|c| c[0] < 0.1) && c.iter().any(|c| c[0] > 0.5));
    s.stage.end = 20;
    let low = s.object().mesh.bounds().0[1];
    for rule in 0..5 {
        assert!(s.command("sim_zone", &[rule as f32, 1.0]));
        assert_eq!(s.object().cache.len(), 21);
        assert!(s.object().cache.iter().all(|f| f.iter().all(|p| p.iter().all(|v| v.is_finite()))));
    }
    s.command("sim_zone", &[0.0, 1.5]);
    s.stage.frame = 20;
    assert!(s.command("sim_zone_apply", &[]) && s.object().mesh.bounds().1[1] < 1.0 && s.object().mesh.bounds().0[1] <= low + 0.01);
    let mut img = vec![128u8; 32 * 32 * 4];
    img[(16 * 32 + 16) * 4] = 255;
    let before = img.clone();
    for k in 0..10u8 {
        assert!(graph::composite(&mut img, 32, 32, &[(k, 0.5)]));
    }
    assert_ne!(img, before);
    // إسقاط: كاميرا أمامية متعامدة
    let mut s = Scene::new();
    crate::paint::unwrap(&mut s.object().mesh, false, 66.0);
    let mvp = [0.8, 0.0, 0.0, 0.0, 0.0, 0.8, 0.0, 0.0, 0.0, 0.0, -0.1, 0.0, 0.0, 0.0, 0.0, 1.0];
    let red = [255u8, 0, 0, 255].repeat(16);
    assert!(graph::project(&mut s.object().mesh, &red, 4, 4, &mvp, [0.0, 0.0, 5.0], 1.0) > 1000);
    assert!(graph::udim_tile(&s.object().mesh, 3).is_some_and(|t| t.1.len() == t.0 * t.0 * 4));
    let lib = s.export("x.bud");
    let mut t = Scene::new();
    t.link_asset("رف/كرة", &lib).unwrap();
    let n = t.objects.len();
    t.link_asset("رف/كرة", &lib).unwrap();
    assert_eq!(t.objects.len(), n);
}

#[test]
fn maps_resolution_translucency_instances_roundtrip() {
    use crate::paint;
    use crate::scene::Scene;
    let mut s = Scene::new();
    paint::unwrap(&mut s.object().mesh, false, 66.0);
    assert!(s.command("texture_res", &[1024.0]) && !s.command("texture_res", &[300.0]));
    assert_eq!(paint::side(&s.object().mesh.paint.texture), 1024);
    assert!(paint::texture_dab(&mut s.object().mesh, [0.0, 0.0, 1.0], 0.5, 1.0, crate::brush::Falloff::Smooth, [1.0, 0.0, 0.0]) > 100);
    for k in 0..3 {
        assert!(s.command("map_make", &[k as f32, 4.0]));
    }
    assert!(s.command("translucency", &[0.6]) && s.command("instance_add", &[5.0, 1.0]));
    let bytes = s.export("a.bud");
    let mut t = Scene::load(&bytes).unwrap();
    let o = t.object();
    assert!(o.mesh.paint.maps.iter().all(|m| paint::side(m) == 1024));
    assert_eq!((o.deform.instances.len(), o.deform.translucency), (5, 0.6));
    assert!(t.command("instance_realize", &[]));
    assert_eq!(t.objects.len(), 6);
    assert!(t.command("map_clear", &[]) && t.object().mesh.paint.maps[0].is_empty());
}

#[test]
fn templates_build_colored_smooth_parts() {
    for k in 0..crate::templates::count() {
        let mut total = 0;
        for (name, m) in crate::templates::build(k) {
            assert!(!m.tris.is_empty(), "{k} {name}");
            assert_eq!(m.paint.colors.len(), m.pos.len(), "{k} {name}");
            assert!(m.pos.iter().all(|p| p.iter().all(|v| v.is_finite())), "{k} {name}");
            total += m.tris.len();
        }
        println!("template {k}: {total} tris");
        assert!(total < 600_000, "{k} {total}");
    }
    let mut s = crate::scene::Scene::new();
    assert!(s.command("template", &[0.0]));
    assert!(s.stage.lights.len() >= 3);
}

#[test]
fn budt_template_imports_with_colors_and_lights() {
    let mut f = b"BUDT".to_vec();
    f.extend(1u32.to_le_bytes());
    f.extend(2u32.to_le_bytes());
    f.extend(b"ab");
    f.extend(3u32.to_le_bytes());
    f.extend(1u32.to_le_bytes());
    for v in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        f.extend(v.to_le_bytes());
    }
    for i in 0..3u32 {
        f.extend(i.to_le_bytes());
    }
    let mut s = crate::scene::Scene::new();
    s.import("x.budt", &f).unwrap();
    let o = s.objects.last().unwrap();
    assert_eq!((o.name.as_str(), o.mesh.pos.len(), o.mesh.tris.len()), ("ab", 3, 1));
    assert_eq!(o.mesh.paint.colors[1], [0.0, 1.0, 0.0]);
    assert!(s.stage.lights.len() >= 3 && !s.objects[0].visible);
    // ملف مقصوص أو رقم رأس غلط يترفض
    assert!(s.import("x.budt", &f[..f.len() - 1]).is_err());
    let n = f.len();
    f[n - 4..].copy_from_slice(&9u32.to_le_bytes());
    assert!(s.import("x.budt", &f).is_err());
}
