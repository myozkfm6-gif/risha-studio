//! مشروع فحص مولّد بالكود: شخصية بسيطة بعظام، حركة، وصورة بشبكة.
use risha_core::model::*;
use risha_core::{io, Engine};
use serde_json::json;
use std::f32::consts::PI;

fn main() {
    let mut d = Document::new("فحص", 800, 600, 24, 48);
    d.layers.clear();
    let bone = |d: &mut Document, name: &str, parent: Option<Id>, x: f32, y: f32, rot: f32, len: f32| {
        let id = d.alloc();
        d.bones.push(Bone::new(id, name, parent, x, y, rot, len));
        id
    };
    let body = bone(&mut d, "الجسم", None, 300.0, 420.0, -PI / 2.0, 170.0);
    let head = bone(&mut d, "الراس", Some(body), 180.0, 0.0, 0.0, 90.0);
    let upper = bone(&mut d, "العضد", Some(body), 150.0, 0.0, PI / 2.0 + 0.3, 100.0);
    let fore = bone(&mut d, "الساعد", Some(upper), 100.0, 0.0, -0.5, 100.0);
    let line = |d: &mut Document, name: &str, b: Id, from: (f32, f32), to: (f32, f32), width: f32, color: u32| {
        let (l, s) = (d.alloc(), d.alloc());
        let points: Vec<_> = (0..=16).map(|i| { let t = i as f32 / 16.0; json!({"x": from.0 + (to.0 - from.0) * t, "y": from.1 + (to.1 - from.1) * t, "p": 1.0}) }).collect();
        let layer: Layer = serde_json::from_value(json!({"id": l, "name": name, "kind": "draw", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal", "bone": b,
            "cells": [{"frame": 0, "strokes": [{"id": s, "color": color, "width": width, "brush": "ink", "opacity": 1.0, "points": points}]}]})).unwrap();
        d.layers.push(layer);
    };
    let w = risha_core::rig::world(&d, &risha_core::rig::rest_locals(&d));
    for (name, b, width, color) in [("جسم", body, 70.0, 0xFF3A6EA5u32), ("راس", head, 90.0, 0xFFE8B98A), ("عضد", upper, 36.0, 0xFF2E5C8A), ("ساعد", fore, 28.0, 0xFFE8B98A)] {
        let i = d.bone_index(b).unwrap();
        let (a, z) = (w[i].apply(0.0, 0.0), w[i].apply(d.bones[i].length, 0.0));
        line(&mut d, name, b, a, z, width, color);
    }
    // صورة مربعات ملونة لفحص الشبكة
    let (iw, ih) = (240u32, 120u32);
    let mut rgba = vec![];
    for y in 0..ih { for x in 0..iw { let on = (x / 30 + y / 30) % 2 == 0; rgba.extend_from_slice(if on { &[240, 150, 60, 255] } else { &[60, 160, 150, 255] }); } }
    let mut bytes = vec![];
    { let mut e = png::Encoder::new(&mut bytes, iw, ih); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.write_header().unwrap().write_image_data(&rgba).unwrap(); }
    let mut e = Engine::new(d);
    let asset = e.add_asset("مربعات.png", "image/png", iw, ih, bytes);
    let lid = e.doc.alloc();
    let layer: Layer = serde_json::from_value(json!({"id": lid, "name": "صورة", "kind": "image", "visible": true, "locked": false, "opacity": 1.0, "blend": "normal",
        "image": {"asset": asset, "x": 620.0, "y": 300.0, "sx": 1.0, "sy": 1.0, "rot": 0.0, "region": 0, "regions": [[0.0, 0.0, 240.0, 120.0]]}})).unwrap();
    e.doc.layers.push(layer);
    let call = |e: &mut Engine, m: &str, a: serde_json::Value| { e.call(m, &a).unwrap_or_else(|x| panic!("{m}: {x}")); };
    call(&mut e, "mesh_bind", json!({"layer": lid, "cols": 6, "rows": 4, "bones": [upper, fore]}));
    for (b, f, v) in [(upper, 0, PI / 2.0 + 0.3), (upper, 24, 0.4), (upper, 47, PI / 2.0 + 0.3), (fore, 0, -0.5), (fore, 24, -1.4), (fore, 47, -0.5)] {
        call(&mut e, "exec", json!({"op": "set_key", "target": {"type": "bone", "id": b}, "channel": "rot", "frame": f, "value": v, "interp": {"kind": "ease"}}));
    }
    std::fs::write("sample.risha", io::encode(&e.doc, &e.assets, "فحص").unwrap()).unwrap();
}
