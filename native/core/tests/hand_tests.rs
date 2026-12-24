//! الأصابع: نقاط حقيقية من قارئ اليد على صور تجربة.
use risha_core::hands::*;
use serde_json::Value;

fn read(n: &str) -> Fingers {
    let v: Value = serde_json::from_str(include_str!("hands.json")).unwrap();
    let p: Vec<[f32; 3]> = serde_json::from_value(v[n].clone()).unwrap(); fingers(&p, v[format!("{n}a")].as_f64().unwrap() as f32).unwrap()
}

#[test]
fn real_photos_pick_the_right_drawing() {
    let names = ["OPEN HAND", "RELAXED", "FIST", "POINTING", "PEACE/V SIGN", "THREE FINGERS", "OK SIGN", "THUMBS UP", "RELAXED SIDE", "Hand03"];
    let list: Vec<(u32, Fingers)> = names.iter().enumerate().filter_map(|(i, n)| shape_of(n).map(|f| (i as u32, f))).collect();
    assert_eq!(list.len(), 8, "الاسم الي ما ينفهم ما ينستعمل");
    for (photo, want) in [("fist0", 2), ("pointing_up0", 3), ("victory0", 4), ("thumb_up0", 7), ("woman_hands0", 0), ("woman_hands1", 0), ("left_hands0", 0), ("right_hands1", 0)] {
        assert_eq!(choose(&list, &read(photo), None), want, "{photo} {:?}", read(photo));
    }
}
#[test]
fn languages_and_nonsense() {
    assert_eq!(shape_of("Puño 2"), Some([0.0; 5])); assert_eq!(shape_of("Abierto"), Some([1.0; 5])); assert_eq!(shape_of("grabbed chest"), None); assert_eq!(shape_of("كف"), Some([1.0; 5]));
    assert!(fingers(&[[0.0; 3]; 20], 1.0).is_none()); assert!(fingers(&[[f32::NAN; 3]; 21], 1.0).is_none());
}
