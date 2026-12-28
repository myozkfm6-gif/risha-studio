//! الحركة الحرة: ثلاث عصي (الراس، الصدر والإيدين، الحوض والرجلين)، كل وحدة قيمتها x,y من -1 إلى 1.
//! القيمة مطلقة من وضع الراحة، فالسحب مرات ما يتراكم، وإرجاع العصا للنص يرجّع الشخصية.
use crate::anim::Local;
use crate::command::Command;
use crate::fx::Fx;
use crate::geom::wrap_angle;
use crate::model::*;
use crate::rig;
use std::f32::consts::FRAC_PI_2;

/// أوامر المفاتيح لحركة جزء واحد بالإطار. `who` = اسم الشخصية إذا المشهد بيه أكثر من وحدة.
pub fn pose(doc: &Document, frame: f32, part: &str, x: f32, y: f32, who: Option<&str>) -> Result<Vec<Command>, String> {
    let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0));
    let mine = |i: usize| who.map_or(true, |w| doc.bones[i].owner.as_deref() == Some(w));
    let rest = rig::rest_locals(doc);
    let world = rig::world(doc, &rest);
    let group: std::collections::HashMap<Id, u8> = crate::limbs::groups(doc).into_iter().collect();
    let roles: Vec<String> = crate::presets::bone_roles(doc).into_iter().map(|r| r.1).collect();
    let named = crate::presets::name_roles(doc);
    let role = |i: usize| if roles[i].is_empty() { named[i].as_str() } else { roles[i].as_str() };
    let find = |want: &str| (0..doc.bones.len()).find(|&i| mine(i) && role(i) == want);
    let parent = |i: usize| doc.bones[i].parent.and_then(|p| doc.bone_index(p));
    let mut keys: Vec<(usize, Channel, f32)> = vec![];
    let mut cmds = vec![];
    let turned = |i: usize, by: f32| rest[i].rot + by * rig::turn_sign(doc, &world, i);
    match part {
        "head" => {
            let head = find("head").or_else(|| find("neck")).ok_or("ما لگيت عظمة الراس")?;
            keys.push((head, Channel::Rot, turned(head, x * 0.16)));
            // لفة الوجه شبه المجسمة (العيون والملامح تمشي والحدود ثابتة)
            let fx = doc.fx.iter().find(|f| matches!(f, Fx::Facing { .. })).cloned();
            let fresh = fx.is_none();
            if let Some(f @ Fx::Facing { pivot, .. }) = fx.or_else(|| crate::facing::build(doc, frame)) {
                if fresh { let mut all = doc.fx.clone(); all.push(f); cmds.push(Command::ReplaceFx { fx: all, camera: doc.camera.clone() }); }
                if let Some(p) = doc.bone_index(pivot) { keys.push((p, Channel::LookX, x)); keys.push((p, Channel::LookY, y)); }
            }
        }
        "upper" => {
            let chest = find("chest").or_else(|| find("body")).or_else(|| find("root"));
            if let Some(c) = chest { keys.push((c, Channel::Rot, turned(c, x * 0.28))); }
            // أعلى عظمة بكل ذراع: أبوها مو من نفس الذراع
            let tops: Vec<usize> = (0..doc.bones.len()).filter(|&i| {
                let g = group.get(&doc.bones[i].id).copied().unwrap_or(0);
                mine(i) && (g == 1 || g == 2) && parent(i).map_or(true, |p| group.get(&doc.bones[p].id).copied().unwrap_or(0) != g)
            }).collect();
            if tops.is_empty() && chest.is_none() { return Err("ما لگيت عظام الصدر والإيدين".into()); }
            for t in tops {
                let a = world[t].angle();
                let goal = if y < 0.0 { -FRAC_PI_2 } else { FRAC_PI_2 };
                keys.push((t, Channel::Rot, turned(t, wrap_angle(goal - a) * y.abs() * 0.85)));
            }
        }
        "lower" => {
            let legs: Vec<_> = crate::presets::two_legs(doc).into_iter().filter(|l| mine(l.thigh)).collect();
            let hip = legs.first().and_then(|l| parent(l.thigh)).or_else(|| find("body")).or_else(|| find("root")).ok_or("ما لگيت عظمة الحوض")?;
            let tall = legs.iter().map(|l| doc.bones[l.thigh].length + l.shin.map_or(0.0, |s| doc.bones[s].length)).fold(0.0f32, f32::max).max(doc.bones[hip].length).max(20.0);
            // الحوض: يمين ويسار، ونزول (قرفصة) أكثر من الصعود حتى القدم ما تنرفع
            let (dx, dy) = (x * tall * 0.22, if y > 0.0 { y * tall * 0.34 } else { y * tall * 0.03 });
            let pw = parent(hip).map(|p| world[p]).unwrap_or_default();
            let o = world[hip].apply(0.0, 0.0);
            let (lx, ly) = pw.invert().unwrap_or_default().apply(o.0 + dx, o.1 + dy);
            keys.push((hip, Channel::X, lx));
            keys.push((hip, Channel::Y, ly));
            let mut moved: Vec<Local> = rest.clone();
            moved[hip].x = lx; moved[hip].y = ly;
            for l in &legs {
                let Some(s) = l.shin else { continue };
                let foot = world[s].apply(doc.bones[s].length, 0.0);
                rig::solve_two_bone(doc, &mut moved, l.thigh, s, foot.0, foot.1, 0.0);
                keys.push((l.thigh, Channel::Rot, moved[l.thigh].rot));
                keys.push((s, Channel::Rot, moved[s].rot));
            }
        }
        _ => return Err("الجزء لازم head أو upper أو lower".into()),
    }
    let fk = frame.max(0.0).round();
    for (i, ch, v) in keys {
        let target = Target::Bone(doc.bones[i].id);
        let has = doc.tracks.iter().find(|t| t.target == target && t.channel == ch);
        // أول مفتاح بوسط المشهد: نثبّت وضع الراحة بالبداية حتى ما ينسحب على كل الفيلم
        if fk > 0.0 && has.map_or(true, |t| t.keys.is_empty()) {
            let value = match ch { Channel::Rot => rest[i].rot, Channel::X => rest[i].x, Channel::Y => rest[i].y, _ => 0.0 };
            cmds.push(Command::SetKey { target, channel: ch, frame: 0.0, value, interp: Interp::Linear });
        }
        let interp = has.and_then(|t| t.keys.iter().find(|k| (k.frame - fk).abs() < 0.01)).map_or(Interp::Linear, |k| k.interp.clone());
        cmds.push(Command::SetKey { target, channel: ch, frame: fk, value: v, interp });
    }
    Ok(cmds)
}
