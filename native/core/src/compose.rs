//! صانع المشاريع الجاهزة: يجمع شخصية بعظامها وحركتها ويا خلفية مشروع ثاني بمشروع ريشة واحد حقيقي قابل للتعديل.
//! كل شي يبقى عظام وطبقات ومفاتيح عادية: الشخصية مربوطة بعظمة «مكان الشخصية» تتحرك وتتكبر وتنقلب.
use crate::geom::Fcmp;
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
    #[serde(skip)]
    pub ch_drop_ids: Vec<Id>,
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

fn refps(d: &mut Document, fps: u32) {
    let k = fps as f32 / d.fps.max(1) as f32;
    let u = |f: u32| (f as f32 * k).round() as u32;
    for t in d.tracks.iter_mut() { for q in t.keys.iter_mut() { q.frame *= k; } }
    for l in d.layers.iter_mut() {
        for c in l.cells.iter_mut() { c.frame = u(c.frame); }
        l.cells.reverse(); l.cells.dedup_by_key(|c| c.frame); l.cells.reverse();
        for h in l.hooks.iter_mut() { for q in h.keys.iter_mut() { q[0] *= k; } }
        if let Some(h) = l.hook_to.as_mut() { h.ref_frame *= k; }
        if let Some(g) = l.lattice.as_mut() { for q in g.keys.iter_mut() { q.frame *= k; } }
        if let Some(p) = l.plus.as_mut() { p.retime(k); }
        for s in l.cells.iter_mut().flat_map(|c| &mut c.strokes) { if let Some(p) = s.plus.as_mut() { p.retime(k); } }
    }
    for s in d.switches.iter_mut() { for q in s.keys.iter_mut() { q[0] = u(q[0]); } s.keys.reverse(); s.keys.dedup_by_key(|q| q[0]); s.keys.reverse(); }
    for v in d.meta.iter_mut().filter(|(n, _)| n.starts_with("anim.")).map(|x| x.1) {
        if let Some((a, b)) = v.split_once('-') { if let (Ok(a), Ok(b)) = (a.trim().parse::<f32>(), b.trim().parse::<f32>()) { *v = format!("{}-{}", (a * k).round(), (b * k).round()); } }
    }
    d.frames = u(d.frames).max(1);
    d.fps = fps;
}

/// وصفة إضافة شخصية لمشهد مفتوح: بحجم الشخصيات الموجودة، على نفس الأرض، وبأوسع مكان فارغ على اللوحة.
/// بالوصفة هم طبقات خلفية ملف الشخصية (تغطي اللوحة وما مربوطة بعظام) حتى ما تغطي المشهد.
pub fn place_beside(scene: &Document, ch: &Document) -> Recipe {
    let (w, h) = (scene.width as f32, scene.height as f32);
    let cb = crate::presets::char_bounds(ch, 0.0).unwrap_or([0.0, 0.0, ch.width as f32, ch.height as f32]);
    let sb = crate::presets::char_bounds(scene, 0.0).filter(|b| b[2] - b[0] > 4.0);
    let actors = crate::cast::boxes(scene);
    let boxes: Vec<[f32; 4]> = if actors.is_empty() { sb.into_iter().collect() } else { actors };
    let (cw, chh) = ((cb[2] - cb[0]).max(1.0), (cb[3] - cb[1]).max(1.0));
    let ground = boxes.iter().map(|b| b[3]).fold(f32::MIN, f32::max);
    let ground = if ground > h * 0.4 && ground < h * 1.02 { ground } else { h * 0.92 };
    let tall = if boxes.is_empty() { h * 0.7 } else { boxes.iter().map(|b| b[3] - b[1]).sum::<f32>() / boxes.len() as f32 };
    let mut scale = (tall / chh).min((ground - h * 0.03) / chh).max(0.02);
    // أوسع فراغ أفقي بين الشخصيات وحواف اللوحة
    let mut xs: Vec<(f32, f32)> = boxes.iter().map(|b| (b[0].max(0.0), b[2].min(w))).collect();
    xs.sort_by(|a, b| a.0.fcmp(&b.0));
    let (mut at, mut gap) = (0.0f32, (0.0f32, 0.0f32));
    for (a, b) in xs.into_iter().chain([(w, w)]) { if a - at > gap.1 - gap.0 { gap = (at, a); } at = at.max(b); }
    let room = (gap.1 - gap.0 - w * 0.04).max(w * 0.1);
    scale = scale.min(room / cw);
    let ch_drop_ids = ch.layers.iter().enumerate().filter(|(li, l)| {
        if ch.bones.is_empty() || !crate::intel::layer_influence(l).0.is_empty() { return false; }
        let ctx = crate::render::frame_ctx(ch, 0.0);
        let (mut a, mut b) = (f32::MAX, f32::MIN);
        for p in crate::render::layer_shapes(ch, &ctx, *li, 0, None).into_iter().flatten() { a = a.min(p.0); b = b.max(p.0); }
        b - a > ch.width as f32 * 0.9
    }).map(|(_, l)| l.id).collect();
    Recipe { title: scene.name.clone(), secs: scene.frames as f32 / scene.fps.max(1) as f32, scale, dir: 1.0,
        anchor: [(cb[0] + cb[2]) * 0.5, cb[3]], place: [(gap.0 + gap.1) * 0.5, ground], ch_drop_ids, ..Default::default() }
}

/// يرجّع بايتات ملف ‎.risha‎ الجديد.
pub fn compose(bg_bytes: &[u8], ch_bytes: &[u8], r: &Recipe) -> Result<Vec<u8>, String> {
    let (bg, ch) = (io::decode(bg_bytes)?, io::decode(ch_bytes)?);
    let (out, assets) = compose_docs(&bg.doc, &bg.assets, ch.doc, &ch.assets, r)?;
    io::encode(&out, &assets, crate::APP_VERSION)
}

/// العظمة الي تشيل الشخصية المضافة لمشهد (مكانها وحجمها واتجاهها).
pub const CARRIER: &str = "مكان الشخصية";

type Assets = std::collections::HashMap<Id, Vec<u8>>;

struct Src<'a> { doc: &'a Document, assets: &'a Assets }
struct Own<'a> { doc: Document, assets: &'a Assets }

/// ينظف مشروع انشالت منه طبقات: العظام الي ما عليها رسم وكل شي يأشر لمحذوف.
pub fn prune(out: &mut Document) {
        let mut need: std::collections::HashSet<Id> = std::collections::HashSet::new();
        for l in &out.layers {
            if let Some(b) = l.bone { need.insert(b); }
            for c in &l.cells { for st in &c.strokes { if let Some(sk) = &st.skin { for w in sk { for b in [w.b0, w.b1, w.b2, w.b3] { if b != 0 { need.insert(b); } } } } } }
            for p in &l.parents { need.insert(p.0); }
            if let Some(me) = l.image.as_ref().and_then(|i| i.mesh.as_ref()) { for w in &me.skin { for b in [w.b0, w.b1, w.b2, w.b3] { if b != 0 { need.insert(b); } } } }
        }
        for _ in 0..8 {
            let n0 = need.len();
            for f in &out.fx { let b = f.bones(); if b.first().map_or(false, |x| need.contains(x)) || matches!(f, crate::fx::Fx::Gaze { .. }) || matches!(f, crate::fx::Fx::IkPin { chain, .. } if out.ik_chains.iter().any(|c| c.id == *chain && c.bones.iter().any(|x| need.contains(x)))) { need.extend(b); } }
            for s in &out.smart_bones { if s.samples.iter().any(|q| !q.points.is_empty() || !q.switch.is_empty() || !q.vis.is_empty() || q.bones.iter().any(|b| need.contains(&b.0))) || !s.paint.is_empty() || !s.grad.is_empty() || !s.alpha.is_empty() { need.insert(s.bone); } }
            if need.len() == n0 { break; }
        }
        let parent: std::collections::HashMap<Id, Option<Id>> = out.bones.iter().map(|b| (b.id, b.parent)).collect();
        for b in need.clone() { let mut p = parent.get(&b).copied().flatten(); while let Some(x) = p { need.insert(x); p = parent.get(&x).copied().flatten(); } }
        out.bones.retain(|b| need.contains(&b.id));
        out.tracks.retain(|t| !matches!(t.target, Target::Bone(id) if !need.contains(&id)));
        out.ik_chains.retain(|k| k.bones.iter().all(|b| need.contains(b)));
        // كلشي يأشر لعظمة أو طبقة محذوفة ينشال، والباقي (عصي، اتجاهات، فيزياء الشخصية الأولى) يبقى شغّال
        let lids: std::collections::HashSet<Id> = out.layers.iter().map(|l| l.id).collect();
        let chains: std::collections::HashSet<Id> = out.ik_chains.iter().map(|c| c.id).collect();
        let ok = |t: &Target| match t { Target::Bone(b) => need.contains(b), Target::Layer(l) => lids.contains(l), _ => true };
        out.smart_bones.retain(|s| need.contains(&s.bone));
        for s in out.smart_bones.iter_mut() { s.alpha.retain(|a| lids.contains(&a.0)); for q in s.samples.iter_mut() { q.bones.retain(|b| need.contains(&b.0)); q.vis.retain(|v| lids.contains(&v.0)); q.z.retain(|v| lids.contains(&v.0)); } }
        for s in out.switches.iter_mut() { for o in s.options.iter_mut() { o.layers.retain(|l| lids.contains(l)); } }
        out.switches.retain(|s| s.options.iter().any(|o| !o.layers.is_empty()));
        out.fx.retain(|f| f.bones().iter().all(|b| need.contains(b)) && !matches!(f, crate::fx::Fx::IkPin { chain, .. } if !chains.contains(chain)));
        for c in out.controllers.iter_mut() { c.bindings.retain(|b| ok(&b.target)); for a in c.actions.iter_mut() { a.deltas.retain(|d| ok(&d.target)); } c.actions.retain(|a| !a.deltas.is_empty()); }
        for v in out.view_sets.iter_mut() { for w in v.views.iter_mut() { w.layers.retain(|l| lids.contains(l)); w.z.retain(|z| lids.contains(&z.0)); } v.views.retain(|w| !w.layers.is_empty()); }
        out.view_sets.retain(|v| !v.views.is_empty());
        let used_ctl: std::collections::HashSet<Id> = out.view_sets.iter().filter_map(|v| v.controller).collect();
        out.controllers.retain(|c| !c.bindings.is_empty() || !c.actions.is_empty() || used_ctl.contains(&c.id));
        for g in out.backs.iter_mut() { g.layers.retain(|l| lids.contains(l)); }
        out.backs.retain(|g| !g.layers.is_empty());
        for d in out.drawers.iter_mut() { for w in d.drawers.iter_mut() { w.bones.retain(|b| need.contains(b)); } d.drawers.retain(|w| !w.bones.is_empty()); }
        out.drawers.retain(|d| !d.drawers.is_empty());
        out.cycles.retain(|t| ok(t));
    }

pub fn compose_docs(bg_doc: &Document, bg_assets: &Assets, ch_doc: Document, ch_assets_in: &Assets, r: &Recipe) -> Result<(Document, Assets), String> {
    let bg = Src { doc: bg_doc, assets: bg_assets };
    let mut ch = Own { doc: ch_doc, assets: ch_assets_in };
    // سرعة مختلفة (24 و30 إطار بالثانية): حركة الشخصية تنزاد أو تنقص إطاراتها حتى تبقى بنفس سرعتها
    if ch.doc.fps != bg.doc.fps { refps(&mut ch.doc, bg.doc.fps.max(1)); }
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
    prune(&mut out);
    let used: std::collections::HashSet<Id> = out.layers.iter().filter_map(|l| l.image.as_ref().map(|i| i.asset)).chain(out.audio.iter().map(|a| a.asset)).collect();
    out.assets.retain(|a| used.contains(&a.id));
    assets.retain(|k, _| used.contains(k));
    { let c: std::collections::HashSet<Id> = out.controllers.iter().map(|c| c.id).collect(); out.tracks.retain(|t| !matches!(t.target, Target::Controller(id) if !c.contains(&id))); }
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
        id: 0, name: CARRIER.into(), parent: None, x: r.place[0], y: r.place[1], rot: 0.0,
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
    let sc = r.scale.max(0.01);
    let sxw = sc * if r.dir < 0.0 { -1.0 } else { 1.0 };
    let pt = |x: f32, y: f32| (r.place[0] + (x - r.anchor[0]) * sxw, r.place[1] + (y - r.anchor[1]) * sc);
    let skin = |w: &mut SkinW| {
        for b in [&mut w.b0, &mut w.b1, &mut w.b2, &mut w.b3] { if *b != 0 { *b = m(*b); } }
        for d in [&mut w.d0, &mut w.d1] { d[0] *= sxw; d[1] *= sc; }
    };
    let mut layers = vec![];
    let ch_removed: Vec<Id> = ch.doc.layers.iter().filter(|l| contains_any(&l.name, &r.ch_drop) || r.ch_drop_ids.contains(&l.id)).map(|l| l.id).collect();
    for l in ch.doc.layers.iter().filter(|l| !ch_removed.contains(&l.id)) {
        let mut nl = l.clone();
        nl.id = bump(m(l.id));
        nl.bone = Some(l.bone.map(m).unwrap_or(0));
        // أقنعة الشخصية (العين جوّا الوجه) لازم تأشر لنسخها الجديدة، والقناع المحذوف ينشال
        nl.clip = l.clip.filter(|c| !ch_removed.contains(c)).map(m);
        for v in [&mut nl.clip_add, &mut nl.clip_sub] { v.retain(|c| !ch_removed.contains(c)); for c in v.iter_mut() { *c = m(*c); } }
        if let Some(img) = nl.image.as_mut() { img.asset = bump(m(img.asset)); }
        for (b, _) in nl.parents.iter_mut() { *b = m(*b); }
        nl.symbol_of = l.symbol_of.filter(|c| !ch_removed.contains(c)).map(m);
        for h in nl.hooks.iter_mut() { h.id = bump(m(h.id)); for k in h.keys.iter_mut() { let q = pt(k[1], k[2]); k[1] = q.0; k[2] = q.1; } }
        nl.hook_to = l.hook_to.clone().filter(|h| !ch_removed.contains(&h.layer)).map(|mut h| { h.layer = m(h.layer); h.hook = m(h.hook); h });
        // بدون مركز محدد المركز هو زاوية لوحة الشخصية: لازم ينذكر حتى يتحول وياها
        if nl.pivot.is_none() && ch.doc.tracks.iter().any(|t| t.target == Target::Layer(l.id) && matches!(t.channel, Channel::X | Channel::Y | Channel::Rot | Channel::Sx)) { nl.pivot = Some([0.0, 0.0]); }
        if let Some(p) = nl.pivot.as_mut() { let q = pt(p[0], p[1]); *p = [q.0, q.1]; }
        nl.mask_grow *= sc;
        if let Some(p) = nl.plus.as_mut() { if ch_removed.contains(&p.patch) { p.patch = 0; } p.moved(&m, &pt); }
        if let Some(g) = nl.lattice.as_mut() {
            let q = pt(g.x, g.y); g.x = q.0; g.y = q.1; g.w *= sxw; g.h *= sc;
            for k in g.keys.iter_mut() { for o in k.offs.iter_mut() { o[0] *= sxw; o[1] *= sc; } }
        }
        for e in nl.effects.iter_mut() {
            match e {
                LayerFx::Shadow { dx, dy, blur, .. } => { *dx *= sxw; *dy *= sc; *blur *= sc; }
                LayerFx::Blur { radius } => *radius *= sc,
                LayerFx::MotionBlur { length, .. } => *length *= sc,
                LayerFx::Pixelate { size } | LayerFx::Crystallize { size } => *size = (*size * sc).max(1.0),
                _ => {}
            }
        }
        if let Some(mesh) = nl.image.as_mut().and_then(|i| i.mesh.as_mut()) {
            for q in mesh.rest.iter_mut() { let v = pt(q[0], q[1]); *q = [v.0, v.1]; }
            for w in mesh.skin.iter_mut() { skin(w); }
        }
        for c in nl.cells.iter_mut() {
            for s in c.strokes.iter_mut() {
                s.id = bump(m(s.id));
                // نقاط الخطوط مخزونة بإحداثيات المشهد بوضع الراحة: ننقلها لمكان الشخصية الجديد وحجمها
                for p in s.points.iter_mut() { let q = pt(p.x, p.y); p.x = q.0; p.y = q.1; }
                s.width *= sc;
                if let Some(p) = s.plus.as_mut() { p.moved(&m, &pt); }
                if let Some(j) = s.joints.as_mut() {
                    j.map(pt);
                    for q in j.list.iter_mut() { for b in [&mut q.b, &mut q.pb, &mut q.nb] { *b = m(*b); } }
                }
                if let Some(sk) = s.skin.as_mut() { for w in sk.iter_mut() { skin(w); } }
                if let Some(g) = s.gradient.as_mut() {
                    g.size *= sc;
                    if let Some(l) = g.line.as_mut() { let (a, b) = (pt(l[0], l[1]), pt(l[2], l[3])); *l = [a.0, a.1, b.0, b.1]; }
                }
                if let Some(h) = s.shade.as_mut() { h.soft *= sc; h.dx *= sxw; h.dy *= sc; h.blur *= sc; }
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
            Target::Controller(id) => Target::Controller(m(id)),
            Target::Camera => continue,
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
        // حركة الطبقة نفسها محسوبة ببكسلات لوحة الشخصية: تتصغر وتنقلب وياها
        if matches!(t.target, Target::Layer(_)) {
            let k = match t.channel { Channel::X => sxw, Channel::Y => sc, Channel::Rot => sxw.signum(), _ => 1.0 };
            for q in piece.iter_mut() { q.value *= k; }
        }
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
    // العظام الذكية والتبديل وسلاسل IK والفيزياء والعصي والأدراج: بدونها شخصية موهو تخسر كفوفها وتعابيرها وأهداف قدمها
    let live = |id: &Id| !ch_removed.contains(id);
    let tg = |t: Target| match t { Target::Bone(b) => Target::Bone(m(b)), Target::Layer(l) => Target::Layer(m(l)), Target::Controller(c) => Target::Controller(m(c)), Target::Camera => Target::Camera };
    for s in &ch.doc.smart_bones {
        let mut n = s.clone();
        n.bone = m(n.bone);
        for q in n.samples.iter_mut() {
            for (b, _) in q.bones.iter_mut() { *b = m(*b); }
            for (k, o) in q.points.iter_mut() { *k = m(*k); for v in o.iter_mut() { v[0] *= sxw; v[1] *= sc; } }
            for (k, _) in q.switch.iter_mut() { *k = m(*k); }
            q.vis.retain(|v| live(&v.0)); for (k, _) in q.vis.iter_mut() { *k = m(*k); }
            q.z.retain(|v| live(&v.0)); for (k, _) in q.z.iter_mut() { *k = m(*k); }
        }
        for (k, _) in n.paint.iter_mut() { *k = m(*k); }
        for (k, _) in n.grad.iter_mut() { *k = m(*k); }
        n.alpha.retain(|a| live(&a.0)); for (k, _) in n.alpha.iter_mut() { *k = m(*k); }
        out.smart_bones.push(n);
    }
    if let Some(p) = &ch.doc.plus {
        let q = out.plus.get_or_insert_with(Default::default);
        for s in &p.styles { let mut s = s.clone(); s.id = bump(m(s.id)); s.width = s.width.map(|w| w * sc); q.styles.push(s); }
        for s in &p.bone_sets {
            let mut s = s.clone(); s.id = bump(m(s.id));
            for o in &mut s.options { for b in &mut o.bones { *b = m(*b); } }
            q.bone_sets.push(s);
        }
    }
    for s in &ch.doc.switches {
        let mut n = s.clone();
        n.id = bump(m(n.id));
        for o in n.options.iter_mut() { o.layers.retain(|l| live(l)); for l in o.layers.iter_mut() { *l = m(*l); } }
        // مفاتيح الاختيار بنفس المقطع المتكرر
        let at = |f: f32| ch.doc.switches.iter().find(|x| x.id == s.id).and_then(|x| x.keys.iter().filter(|k| k[0] as f32 <= f).last().map(|k| k[1])).unwrap_or(s.default);
        let mut keys: Vec<[u32; 2]> = vec![];
        let mut rep = 0.0;
        while !s.keys.is_empty() && rep * seg < frames as f32 {
            keys.push([(rep * seg).round() as u32, at(a)]);
            for k in s.keys.iter().filter(|k| k[0] as f32 > a && k[0] as f32 <= b) { let f = k[0] as f32 - a + rep * seg; if f < frames as f32 { keys.push([f.round() as u32, k[1]]); } }
            rep += 1.0;
        }
        n.keys = keys;
        out.switches.push(n);
    }
    for k in &ch.doc.ik_chains { let mut n = k.clone(); n.id = bump(m(n.id)); for b in n.bones.iter_mut() { *b = m(*b); } out.ik_chains.push(n); }
    for f in &ch.doc.fx {
        use crate::fx::Fx;
        let mut n = f.clone();
        n.set_id(bump(m(f.id())));
        match &mut n {
            Fx::Spring { bone, gravity, wind, .. } => { *bone = m(*bone); *gravity *= sc; *wind *= sc; }
            Fx::Wiggle { bone, .. } | Fx::Squash { bone, .. } => *bone = m(*bone),
            Fx::LookAt { bone, target, .. } | Fx::StretchTo { bone, target, .. } => { *bone = m(*bone); *target = m(*target); }
            Fx::CopyLoc { bone, source, dx, dy, .. } => { *bone = m(*bone); *source = m(*source); *dx *= sxw; *dy *= sc; }
            Fx::CopyRot { bone, source, .. } | Fx::Driver { bone, source, .. } => { *bone = m(*bone); *source = m(*source); }
            Fx::IkPin { chain, target, .. } => { *chain = m(*chain); *target = m(*target); }
            // نقاط الشخصية المضافة: بعد دمجها محسوبة بمكانها الأصلي، فشكل الراس يبقى صح
            Fx::Facing { pivot, tops, head, .. } => { *pivot = m(*pivot); for t in tops.iter_mut() { *t = m(*t); } if let Some(h) = head { h.bone = m(h.bone); } }
            Fx::Gaze { target, eyes, .. } => { *target = m(*target); for e in eyes { for p in e.white.iter_mut().chain(&mut e.pupil) { *p = m(*p); } } }
            // جسيمات طالعة من عظمة الشخصية تجي وياها؛ مؤثرات المشهد كله (مطر، اهتزاز كاميرا، عمق) تبقى مال الخلفية
            Fx::Particles(p) if p.bone.is_some() => { p.bone = p.bone.map(m); p.layer = p.layer.filter(|l| live(l)).map(m); p.size *= sc; p.speed *= sc; }
            _ => continue,
        }
        out.fx.push(n);
    }
    for c in &ch.doc.controllers {
        let mut n = c.clone();
        n.id = bump(m(n.id));
        for b in n.bindings.iter_mut() { b.target = tg(b.target); }
        for x in n.actions.iter_mut() { for d in x.deltas.iter_mut() { d.target = tg(d.target); } }
        out.controllers.push(n);
    }
    for v in &ch.doc.view_sets {
        let mut n = v.clone();
        n.id = bump(m(n.id)); n.controller = n.controller.map(m);
        for w in n.views.iter_mut() {
            w.layers.retain(|l| live(l)); for l in w.layers.iter_mut() { *l = m(*l); }
            w.z.retain(|l| live(&l.0)); for (l, _) in w.z.iter_mut() { *l = m(*l); }
        }
        out.view_sets.push(n);
    }
    for g in &ch.doc.backs {
        let mut n = g.clone();
        n.layers.retain(|l| live(l)); for l in n.layers.iter_mut() { *l = m(*l); }
        n.dx *= sxw; n.dy *= sc; n.blur *= sc; n.grow *= sc;
        out.backs.push(n);
    }
    for d in &ch.doc.drawers { let mut n = d.clone(); for w in n.drawers.iter_mut() { for b in w.bones.iter_mut() { *b = m(*b); } } out.drawers.push(n); }
    out.cycles.extend(ch.doc.cycles.iter().filter(|t| !matches!(t, Target::Camera) && !matches!(t, Target::Layer(l) if !live(l))).map(|t| tg(*t)));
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
    Ok((out, assets))
}
