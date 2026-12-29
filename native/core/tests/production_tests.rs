use risha_core::{model::*, Engine};
use serde_json::{json, Value};

fn call(e: &mut Engine, m: &str, a: Value) -> Value { e.call(m, &a).unwrap_or_else(|x| panic!("{m}: {x}")) }

fn bone(id: u64, parent: Option<u64>, x: f32, y: f32) -> Bone {
    serde_json::from_value(json!({"id": id, "name": format!("b{id}"), "parent": parent, "x": x, "y": y, "rot": 0.0, "sx": 1.0, "sy": 1.0, "length": 40.0, "color": 0u32})).unwrap()
}

/// شخصيتين: واحدة بعظمتين وواحدة بعظمة.
fn scene() -> Engine {
    let mut d = Document::new("ت", 800, 600, 24, 48);
    d.bones = vec![bone(101, None, 100.0, 300.0), bone(102, Some(101), 40.0, 0.0), bone(103, None, 500.0, 300.0)];
    d.next_id = 200;
    Engine::from_bytes(&risha_core::io::encode(&d, &Default::default(), "t").unwrap()).unwrap().0
}

#[test]
fn rigs_are_separate_trees_and_can_be_renamed() {
    let mut e = scene();
    let r = call(&mut e, "rigs", json!({}));
    assert_eq!(r.as_array().unwrap().len(), 2);
    assert_eq!(r[0]["root"], 101);
    assert_eq!(r[0]["bones"], json!([101, 102]));
    call(&mut e, "rig_rename", json!({"root": 101, "name": "جمجمة"}));
    assert_eq!(call(&mut e, "rigs", json!({}))[0]["name"], "جمجمة");
}

#[test]
fn transform_moves_and_scales_one_character_only() {
    let mut e = scene();
    call(&mut e, "rig_transform", json!({"root": 101, "dx": 10.0, "dy": -20.0, "scale": 2.0}));
    let b = &e.doc.bones;
    assert_eq!((b[0].x, b[0].y, b[0].sx), (110.0, 280.0, 2.0));
    assert_eq!((b[2].x, b[2].y, b[2].sx), (500.0, 300.0, 1.0));
    call(&mut e, "undo", json!({}));
    assert_eq!(e.doc.bones[0].x, 100.0);
    // مفتاح بإطار: الوقفة الأصلية ما تتغير
    call(&mut e, "rig_transform", json!({"root": 101, "dx": 30.0, "frame": 12}));
    assert_eq!(e.doc.bones[0].x, 100.0);
    assert!(e.doc.tracks.iter().any(|t| t.target == Target::Bone(101) && t.channel == Channel::X && t.keys[0].value == 130.0));
}

#[test]
fn sticks_are_created_once_recorded_in_one_step_and_removed_with_their_keys() {
    let mut e = scene();
    let id = call(&mut e, "stick_add", json!({"bone": 102, "x": 0.8, "y": 0.3})).as_u64().unwrap();
    assert_eq!(call(&mut e, "stick_add", json!({"bone": 102})).as_u64().unwrap(), id);
    assert_eq!(call(&mut e, "stick_all", json!({"root": 101}))["added"], 1);
    let samples: Vec<[f32; 3]> = (0..60).map(|f| [f as f32, (f as f32 * 0.1).cos(), (f as f32 * 0.1).sin()]).collect();
    call(&mut e, "controller_drag", json!({"id": id, "x": 0.0, "y": 1.0}));
    assert_eq!(call(&mut e, "record_stick", json!({"id": id, "samples": samples}))["keys"], 60);
    assert_eq!(e.doc.frames, 60);
    let keys = |e: &Engine| e.doc.tracks.iter().filter(|t| t.target == Target::Controller(id)).map(|t| t.keys.len()).sum::<usize>();
    assert_eq!(keys(&e), 120);
    call(&mut e, "undo", json!({}));
    assert_eq!((keys(&e), e.doc.frames), (0, 48));
    call(&mut e, "redo", json!({}));
    call(&mut e, "controller_remove", json!({"id": id}));
    assert_eq!(keys(&e), 0);
    assert_eq!(call(&mut e, "stick_clear", json!({}))["removed"], 1);
}

#[test]
fn old_audio_clips_still_load_and_new_fields_survive() {
    let old: AudioClip = serde_json::from_value(json!({"id": 1, "asset": 2, "name": "x", "start": 3.0})).unwrap();
    assert_eq!((old.volume, old.speed, old.len, old.owner.as_str()), (1.0, 1.0, 0.0, ""));
    let v = serde_json::to_value(&old).unwrap();
    assert!(v.get("speed").is_none() && v.get("len").is_none());
    let mut e = scene();
    let asset = e.add_asset("x", "audio/wav", 1, 1, vec![1, 2, 3]);
    call(&mut e, "set_audio", json!({"clips": [{"id": 0, "asset": asset, "name": "x", "start": 0.0, "len": 2.5, "speed": 1.5, "fade_in": 0.5, "owner": "جمجمة", "role": "music"}]}));
    let bytes = e.save_bytes().unwrap();
    let (e2, _) = Engine::from_bytes(&bytes).unwrap();
    let c = &e2.doc.audio[0];
    assert_eq!((c.len, c.speed, c.fade_in, c.owner.as_str(), c.role.as_str()), (2.5, 1.5, 0.5, "جمجمة", "music"));
}
