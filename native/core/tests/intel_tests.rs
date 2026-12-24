//! محلل الشخصية وفاحص الحركة: المشي 4 ثواني من حافة اللوحة للحافة الثانية لازم ينجح بكل الفحوصات
//! على شخصيات مختلفة (بشر، حيوانات، وشخصية موهو بأهداف IK)، وبالاتجاهين.
use risha_core::Engine;
use serde_json::{json, Value};

fn load(name: &str) -> Engine {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/src/main/assets/examples").join(format!("{name}.risha"));
    Engine::new(risha_core::io::decode(&std::fs::read(&p).unwrap()).unwrap().doc)
}

#[test]
fn profile_finds_body_parts_even_with_moho_bone_names() {
    let e = load("moho_officer");
    let mut e = e; let p = e.call("character_profile", &json!({})).unwrap();
    let main = &p["characters"][0];
    let parts = &main["parts"];
    for part in ["head", "neck", "spine", "pelvis"] { assert_eq!(parts[part], true, "الجزء {part} مو موجود: {parts}"); }
    for part in ["arms", "forearms", "legs", "shins"] { assert_eq!(parts[part], 2, "{part}: {parts}"); }
    assert_eq!(main["kind"], "biped");
    assert!(p["ik_chains"].as_u64().unwrap() >= 2);
    assert_eq!(p["ready"], true);
}

#[test]
fn four_second_walk_across_canvas_passes_every_check() {
    for name in ["fox", "goat", "mouse", "pd_adventurer", "kt_pig_chef", "moho_officer"] {
        for dir in [1.0, -1.0] {
            let mut e = load(name);
            let n = e.doc.fps as u32 * 4;
            e.call("exec", &json!({"op": "set_doc", "frames": n})).unwrap();
            e.call("clear_bone_tracks", &json!({})).unwrap();
            e.call("apply_preset", &json!({"name": "walk", "from": 0, "to": n - 1, "across": true, "from_edge": true, "direction": dir})).unwrap();
            let r: Value = e.call("motion_check", &json!({"from": 0, "to": n - 1, "travel": dir, "reach_edge": true, "gait": true, "seconds": 4})).unwrap();
            let bad: Vec<String> = r["checks"].as_array().unwrap().iter().filter(|c| c["ok"] == false).map(|c| format!("{}: {}", c["id"], c["note"])).collect();
            assert!(bad.is_empty(), "{name} اتجاه {dir}: {bad:?}");
            assert!(r["dx"].as_f64().unwrap() * dir > 300.0);
        }
    }
}

#[test]
fn motion_check_catches_a_bad_walk() {
    // مشي بدون عبور ولا مفاتيح: الفحص لازم يكشف إنه ما وصل للحافة
    let mut e = load("fox");
    let n = e.doc.fps as u32 * 4;
    e.call("exec", &json!({"op": "set_doc", "frames": n})).unwrap();
    e.call("clear_bone_tracks", &json!({})).unwrap();
    let r = e.call("motion_check", &json!({"from": 0, "to": n - 1, "travel": 1, "reach_edge": true, "gait": true})).unwrap();
    assert_eq!(r["ok"], false);
    let ids: Vec<&str> = r["checks"].as_array().unwrap().iter().filter(|c| c["ok"] == false).filter_map(|c| c["id"].as_str()).collect();
    assert!(ids.contains(&"moved") && ids.contains(&"reach"), "{ids:?}");
}
