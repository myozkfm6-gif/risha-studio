//! صانع المشاريع الجاهزة: يجمع شخصية بعظامها وحركتها ويا خلفية مشروع ثاني بمشروع ريشة واحد حقيقي قابل للتعديل.
//! كل شي يبقى عظام وطبقات ومفاتيح عادية: الشخصية مربوطة بعظمة «مكان الشخصية» تتحرك وتتكبر وتنقلب.
use crate::io;
use crate::model::*;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Recipe {
    pub title: String,
    /// طبقات الخلفية المحتفظ بها (جزء من الاسم). فارغة = كل الطبقات.
    pub bg_keep: Vec<String>,
    /// طبقات الخلفية المحذوفة (جزء من الاسم).
    pub bg_drop: Vec<String>,
    /// طبقات الخلفية اللي تنرسم قدام الشخصية.
    pub bg_front: Vec<String>,
    /// طبقات ملف الشخصية المحذوفة (خلفيتها الأصلية مثلاً).
    pub ch_drop: Vec<String>,
    /// اسم حركة الشخصية (meta anim.<name>)، أو فارغ = كل الخط الزمني.
    pub anim: String,
    pub secs: f32,
    /// نقطة وقوف الشخصية بإحداثيات ملفها (أسفل القدمين).
    pub anchor: [f32; 2],
    /// مكانها بإحداثيات الخلفية.
    pub place: [f32; 2],
    pub scale: f32,
    /// 1 يمين، -1 يسار (تنقلب الشخصية).
    pub dir: f32,
    /// تمشي من طرف اللوحة للطرف الثاني.
    pub across: bool,
}

fn contains_any(name: &str, pats: &[String]) -> bool {
    pats.iter().any(|p| !p.is_empty() && name.contains(p.as_str()))
}

fn anim_range(doc: &Document, name: &str) -> Option<(f32, f32)> {
    let r = doc.meta.get(&format!("anim.{name}"))?;
    let (a, b) = r.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

/// يرجّع بايتات ملف ‎.risha‎ الجديد.
pub fn compose(bg_bytes: &[u8], ch_bytes: &[u8], r: &Recipe) -> Result<Vec<u8>, String> {
    let bg = io::decode(bg_bytes)?;
    let ch = io::decode(ch_bytes)?;
    let mut out = bg.doc.clone();
    let mut assets = bg.assets.clone();
    let fps = out.fps.max(1);
    let frames = ((r.secs.max(1.0)) * fps as f32).round().max(1.0) as u32;
    out.frames = frames;
    out.name = if r.title.is_empty() { format!("{} — {}", ch.doc.name, bg.doc.name) } else { r.title.clone() };

    // ── الخلفية: نحذف شخصيات/عناصر الخلفية غير المطلوبة
    let keep = |l: &Layer| (r.bg_keep.is_empty() || contains_any(&l.name, &r.bg_keep)) && !contains_any(&l.name, &r.bg_drop);
    let removed: Vec<Id> = out.layers.iter().filter(|l| !keep(l)).map(|l| l.id).collect();
    out.layers.retain(|l| keep(l));
    out.tracks.retain(|t| !matches!(t.target, Target::Layer(id) if removed.contains(&id)));
    out.controllers.clear();
    out.view_sets.clear();
    // عظام الخلفية الي ما عليها رسم (هيكل شخصية محذوفة) تنحذف مع مساراتها
    {
        let mut need: std::collections::HashSet<Id> = std::collections::HashSet::new();
        for l in &out.layers {
            if let Some(b) = l.bone { need.insert(b); }
            for c in &l.cells { for st in &c.strokes { if let Some(sk) = &st.skin { for w in sk { for b in [w.b0, w.b1, w.b2, w.b3] { if b != 0 { need.insert(b); } } } } } }
        }
        let parent: std::collections::HashMap<Id, Option<Id>> = out.bones.iter().map(|b| (b.id, b.parent)).collect();
        for b in need.clone() { let mut p = parent.get(&b).copied().flatten(); while let Some(x) = p { need.insert(x); p = parent.get(&x).copied().flatten(); } }
        out.bones.retain(|b| need.contains(&b.id));
        out.tracks.retain(|t| !matches!(t.target, Target::Bone(id) if !need.contains(&id)));
        out.ik_chains.retain(|k| k.bones.iter().all(|b| need.contains(b)));
    }
    let used: std::collections::HashSet<Id> = out.layers.iter().filter_map(|l| l.image.as_ref().map(|i| i.asset)).collect();
    out.assets.retain(|a| used.contains(&a.id));
    assets.retain(|k, _| used.contains(k));
    // المشهد المدموج ما إله ملف موهو أصلي واحد يرجعله
    out.meta.remove(crate::import::moho_back::META);
    // حركة الخلفية (تمرير، غيوم...) تتكرر على طول المشهد
    let bg_len = bg.doc.frames.max(1) as f32;
    for t in out.tracks.iter_mut() {
        let base: Vec<Key> = t.keys.clone();
        let mut keys = vec![];
        let mut rep = 0.0;
        while rep * bg_len < frames as f32 {
            for k in &base {
                let f = k.frame + rep * bg_len;
                if f < frames as f32 + bg_len { keys.push(Key { frame: f, ..*k }); }
            }
            rep += 1.0;
            if base.len() <= 1 { break; }
        }
        t.keys = keys;
    }

    // ── الشخصية: أرقام جديدة لكل شي حتى ما تتعارض
    let off = out.next_id;
    let m = |id: Id| id + off;
    let mut max_id = off;
    let mut bump = |id: Id| { if id > max_id { max_id = id; } id };
    let wrapper = Bone {
        id: 0, name: "مكان الشخصية".into(), parent: None, x: r.place[0], y: r.place[1], rot: 0.0,
        sx: r.scale.max(0.01) * if r.dir < 0.0 { -1.0 } else { 1.0 }, sy: r.scale.max(0.01), length: 40.0,
        color: 0xFFFF8A1E, limit: None, locked: false, hidden: false, fixed_angle: false, squash: 0.0, solo_scale: false, group: None, part: Some("root".into()), owner: None,
    };
    let mut bones = vec![];
    let roots: Vec<Id> = ch.doc.bones.iter().filter(|b| b.parent.is_none()).map(|b| b.id).collect();
    for b in &ch.doc.bones {
        let mut nb = b.clone();
        nb.id = bump(m(b.id));
        nb.parent = Some(b.parent.map(m).unwrap_or(0));
        if b.parent.is_none() { nb.x -= r.anchor[0]; nb.y -= r.anchor[1]; }
        bones.push(nb);
    }
    let mut layers = vec![];
    let ch_removed: Vec<Id> = ch.doc.layers.iter().filter(|l| contains_any(&l.name, &r.ch_drop)).map(|l| l.id).collect();
    for l in ch.doc.layers.iter().filter(|l| !ch_removed.contains(&l.id)) {
        let mut nl = l.clone();
        nl.id = bump(m(l.id));
        nl.bone = Some(l.bone.map(m).unwrap_or(0));
        // أقنعة الشخصية (العين جوّا الوجه) لازم تأشر لنسخها الجديدة، والقناع المحذوف ينشال
        nl.clip = l.clip.filter(|c| !ch_removed.contains(c)).map(m);
        for v in [&mut nl.clip_add, &mut nl.clip_sub] { v.retain(|c| !ch_removed.contains(c)); for c in v.iter_mut() { *c = m(*c); } }
        if let Some(img) = nl.image.as_mut() { img.asset = bump(m(img.asset)); }
        for c in nl.cells.iter_mut() {
            for s in c.strokes.iter_mut() {
                s.id = bump(m(s.id));
                // نقاط الخطوط مخزونة بإحداثيات المشهد بوضع الراحة: ننقلها لمكان الشخصية الجديد وحجمها
                let sxw = r.scale.max(0.01) * if r.dir < 0.0 { -1.0 } else { 1.0 };
                for p in s.points.iter_mut() {
                    p.x = r.place[0] + (p.x - r.anchor[0]) * sxw;
                    p.y = r.place[1] + (p.y - r.anchor[1]) * r.scale.max(0.01);
                }
                s.width *= r.scale.max(0.01);
                if let Some(j) = s.joints.as_mut() {
                    j.map(|x, y| (r.place[0] + (x - r.anchor[0]) * sxw, r.place[1] + (y - r.anchor[1]) * r.scale.max(0.01)));
                    for q in j.list.iter_mut() { for b in [&mut q.b, &mut q.pb, &mut q.nb] { *b = m(*b); } }
                }
                if let Some(sk) = s.skin.as_mut() {
                    for w in sk.iter_mut() {
                        for b in [&mut w.b0, &mut w.b1, &mut w.b2, &mut w.b3] { if *b != 0 { *b = m(*b); } }
                    }
                }
            }
        }
        layers.push(nl);
    }
    let mut ch_assets = vec![];
    let ch_used: std::collections::HashSet<Id> = layers.iter().filter_map(|l: &Layer| l.image.as_ref().map(|i| i.asset - off)).collect();
    for a in ch.doc.assets.iter().filter(|a| ch_used.contains(&a.id)) {
        let mut na = a.clone(); na.id = bump(m(a.id)); ch_assets.push(na);
        if let Some(b) = ch.assets.get(&a.id) { assets.insert(m(a.id), b.clone()); }
    }
    // الحركة: المقطع المطلوب يتكرر لحد نهاية المشهد
    let (a, b) = if r.anim.is_empty() { (0.0, ch.doc.frames.max(1) as f32 - 1.0) } else {
        anim_range(&ch.doc, &r.anim).ok_or_else(|| format!("الحركة «{}» مو موجودة بالشخصية", r.anim))?
    };
    let seg = (b - a + 1.0).max(1.0);
    let mut tracks = vec![];
    for t in &ch.doc.tracks {
        let target = match t.target {
            Target::Bone(id) => Target::Bone(m(id)),
            Target::Layer(id) if ch_removed.contains(&id) => continue,
            Target::Layer(id) => Target::Layer(m(id)),
            Target::Controller(_) | Target::Camera => continue,
        };
        let is_root = matches!(t.target, Target::Bone(id) if roots.contains(&id));
        let shift = if is_root { match t.channel { Channel::X => r.anchor[0], Channel::Y => r.anchor[1], _ => 0.0 } } else { 0.0 };
        // قيمة بداية المقطع (آخر مفتاح قبله) + المفاتيح داخل المقطع
        let mut piece: Vec<Key> = vec![];
        // قيمة البداية محسوبة بالضبط عند a (حتى لو بين مفتاحين)
        let ang = matches!(t.channel, Channel::Rot);
        if let Some(k0) = t.keys.iter().filter(|k| k.frame <= a + 1e-3).last() {
            let v = crate::anim::sample(&t.keys, a, ang).unwrap_or(k0.value);
            piece.push(Key { frame: 0.0, value: v, interp: k0.interp });
        }
        for k in t.keys.iter().filter(|k| k.frame > a + 1e-3 && k.frame <= b + 1e-3) { piece.push(Key { frame: k.frame - a, ..*k }); }
        // المقطع يكمل للمفتاح الي بعده: مثلاً «قفز» وضعية وحدة تنتقل للسقوط بعد b
        if let (Some(last), Some(_)) = (piece.last().copied(), t.keys.iter().find(|k| k.frame > b + 1e-3)) {
            if last.frame < seg - 1.0 - 1e-3 {
                if let Some(v) = crate::anim::sample(&t.keys, b + 1.0, ang) {
                    if last.interp != Interp::Step { piece.push(Key { frame: seg - 1.0, value: v, interp: last.interp }); }
                }
            }
        }
        if piece.is_empty() { continue; }
        let mut keys = vec![];
        let mut rep = 0.0;
        while rep * seg < frames as f32 {
            for k in &piece {
                let f = k.frame + rep * seg;
                if f <= frames as f32 { keys.push(Key { frame: f, value: k.value - shift, interp: k.interp }); }
            }
            rep += 1.0;
        }
        tracks.push(Track { target, channel: t.channel, keys });
    }
    let wid = max_id + 1;
    let mut wrapper = wrapper;
    wrapper.id = wid;
    for nb in bones.iter_mut() { if nb.parent == Some(0) { nb.parent = Some(wid); } }
    for nl in layers.iter_mut() { if nl.bone == Some(0) { nl.bone = Some(wid); } }
    if r.across {
        let margin = out.width as f32 * 0.12;
        let (x0, x1) = if r.dir < 0.0 { (out.width as f32 - margin, margin) } else { (margin, out.width as f32 - margin) };
        tracks.push(Track { target: Target::Bone(wid), channel: Channel::X, keys: vec![
            Key { frame: 0.0, value: x0, interp: Interp::Linear }, Key { frame: frames as f32 - 1.0, value: x1, interp: Interp::Linear }] });
    }
    out.bones.push(wrapper);
    out.bones.extend(bones);
    // ترتيب الرسم: الخلفية، الشخصية، ثم عناصر المقدمة
    let (front, back): (Vec<Layer>, Vec<Layer>) = std::mem::take(&mut out.layers).into_iter().partition(|l| contains_any(&l.name, &r.bg_front));
    out.layers = back;
    out.layers.extend(layers);
    out.layers.extend(front);
    out.tracks.extend(tracks);
    out.assets.extend(ch_assets);
    out.next_id = wid + 1;
    out.meta.retain(|k, _| !k.starts_with("anim.") && k != "warnings");
    out.meta.insert("anim.مشهد".into(), format!("0-{}", frames - 1));
    out.meta.insert("composed_from".into(), format!("{} + {}", ch.doc.name, bg.doc.name));
    for key in ["license", "copyright", "source"] {
        let v: Vec<String> = [bg.doc.meta.get(key), ch.doc.meta.get(key)].into_iter().flatten().cloned().collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        if !v.is_empty() { out.meta.insert(key.into(), v.join(" | ")); }
    }
    io::encode(&out, &assets, crate::APP_VERSION)
}
