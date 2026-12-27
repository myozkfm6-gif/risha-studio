use risha_core::{limbs, model::*};

fn doc() -> Document {
    let mut d = Document::new("t", 500, 500, 24, 24);
    for (id, n, p, x, rot) in [(1, "root", None, 250.0, 0.0), (2, "torso", Some(1), 0.0, -1.57), (3, "arm_upper_l", Some(2), 60.0, -1.5), (4, "arm_lower_l", Some(3), 60.0, 0.0)] {
        d.bones.push(Bone::new(id, n, p, x, if id == 1 { 250.0 } else { 0.0 }, rot, 60.0));
    }
    d.next_id = 10;
    d
}

#[test]
fn hand_sits_on_the_tip_and_takes_the_arm_colour_group() {
    let mut d = doc();
    let made = limbs::add(&mut d, 4, "hand").unwrap();
    assert_eq!(made.len(), 11);
    let w = risha_core::rig::world(&d, &risha_core::rig::rest_locals(&d));
    let tip = w[d.bone_index(4).unwrap()].apply(60.0, 0.0);
    let palm = w[d.bone_index(made[0]).unwrap()];
    assert!((palm.tx - tip.0).abs() < 0.1 && (palm.ty - tip.1).abs() < 0.1);
    let g: std::collections::HashMap<_, _> = limbs::groups(&d).into_iter().collect();
    assert_eq!(g[&4], 1);
    assert!(made.iter().all(|i| g[i] == 1), "{g:?}");
    // مرة ثانية: أسماء ما تتكرر
    limbs::add(&mut d, 4, "hand").unwrap();
    let names: std::collections::HashSet<_> = d.bones.iter().map(|b| &b.name).collect();
    assert_eq!(names.len(), d.bones.len());
    assert!(limbs::add(&mut d, 999, "hand").is_err());
    assert!(limbs::add(&mut d, 4, "x").is_err());
    assert_eq!(limbs::add(&mut d, 4, "foot").unwrap().len(), 2);
}
