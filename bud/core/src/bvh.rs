//! ملفات حركة BVH: استيراد كهيكل وحركة، أو نقلها على الهيكل الموجود بأسماء العظام.
use crate::affine::{M, I};
use crate::anim::{Action, Target};
use crate::math::*;
use crate::rig::{self, Bone, Pose};
use crate::scene::Scene;

pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub offset: V3,
    pub end: Option<V3>,
    channels: Vec<u8>,
}

pub struct Motion {
    pub joints: Vec<Joint>,
    pub frames: Vec<Vec<f32>>,
    pub time: f32,
}

pub fn parse(text: &str) -> Result<Motion, String> {
    let bad = || "ملف BVH تالف".to_string();
    let mut it = text.split_whitespace();
    let mut joints: Vec<Joint> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut in_end = false;
    let mut pending: Option<usize> = None;
    let num = |it: &mut std::str::SplitWhitespace| it.next().and_then(|s| s.parse::<f32>().ok()).filter(|v| v.is_finite()).ok_or_else(bad);
    while let Some(word) = it.next() {
        match word {
            "ROOT" | "JOINT" => {
                let name = it.next().ok_or_else(bad)?.to_string();
                joints.push(Joint { name, parent: stack.last().copied(), offset: [0.0; 3], end: None, channels: Vec::new() });
                pending = Some(joints.len() - 1);
                if joints.len() > 512 {
                    return Err(bad());
                }
            }
            "End" => {
                it.next();
                in_end = true;
            }
            "{" if !in_end => stack.push(pending.take().ok_or_else(bad)?),
            "}" => {
                if in_end {
                    in_end = false;
                } else {
                    stack.pop().ok_or_else(bad)?;
                }
            }
            "OFFSET" => {
                let v = [num(&mut it)?, num(&mut it)?, num(&mut it)?];
                let &j = stack.last().ok_or_else(bad)?;
                if in_end {
                    joints[j].end = Some(v);
                } else {
                    joints[j].offset = v;
                }
            }
            "CHANNELS" => {
                let n = num(&mut it)? as usize;
                let &j = stack.last().ok_or_else(bad)?;
                for _ in 0..n.min(6) {
                    let c = match it.next().ok_or_else(bad)? {
                        "Xposition" => 0,
                        "Yposition" => 1,
                        "Zposition" => 2,
                        "Xrotation" => 3,
                        "Yrotation" => 4,
                        "Zrotation" => 5,
                        _ => return Err(bad()),
                    };
                    joints[j].channels.push(c);
                }
            }
            "MOTION" => break,
            _ => {}
        }
    }
    let mut count = 0;
    let mut time = 1.0 / 30.0;
    while let Some(word) = it.next() {
        if word == "Frames:" {
            count = num(&mut it)? as usize;
        } else if word == "Time:" {
            time = num(&mut it)?;
            break;
        }
    }
    let width: usize = joints.iter().map(|j| j.channels.len()).sum();
    if joints.is_empty() || width == 0 || count == 0 || count > 20_000 {
        return Err(bad());
    }
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        let mut f = Vec::with_capacity(width);
        for _ in 0..width {
            f.push(num(&mut it)?);
        }
        frames.push(f);
    }
    Ok(Motion { joints, frames, time })
}

/// مواقع المفاصل بوضع الراحة
fn rest_points(m: &Motion) -> Vec<V3> {
    let mut at: Vec<V3> = Vec::new();
    for j in &m.joints {
        let base = j.parent.map_or([0.0; 3], |p| at[p]);
        at.push(add(base, j.offset));
    }
    at
}

/// دوران كل مفصل (محلي) وموقع الجذر بإطار
fn sample(m: &Motion, frame: &[f32]) -> (Vec<M>, V3) {
    let mut k = 0;
    let mut root = m.joints[0].offset;
    let rot = m.joints.iter().enumerate().map(|(i, j)| {
        let mut r = I;
        for &c in &j.channels {
            let v = frame[k];
            k += 1;
            if c < 3 {
                if i == 0 {
                    root[c as usize] = v;
                }
            } else {
                let mut axis = [0.0; 3];
                axis[c as usize - 3] = 1.0;
                // ترتيب القنوات: المصفوفة تنضرب من اليمين
                r = r.mul(&I.turned(axis, v.to_radians()));
            }
        }
        r
    }).collect();
    (rot, root)
}

/// أسماء شائعة بملفات الحركة ← أسماء الهيكل البشري
fn arabic(name: &str) -> Option<String> {
    let n = name.to_lowercase().replace(['_', '-', ' ', '.'], "");
    let n = n.rsplit(':').next().unwrap_or(&n).to_string();
    let side = if n.starts_with("left") || n.starts_with('l') && (n.starts_with("lf") || n.starts_with("lh") || n.starts_with("lthigh") || n.starts_with("lshin") || n.starts_with("lupper") || n.starts_with("lfore") || n.starts_with("lcollar")) {
        Some("يسار")
    } else if n.starts_with("right") || n.starts_with('r') && (n.starts_with("rf") || n.starts_with("rh") || n.starts_with("rthigh") || n.starts_with("rshin") || n.starts_with("rupper") || n.starts_with("rfore") || n.starts_with("rcollar")) {
        Some("يمين")
    } else {
        None
    };
    let core = n.trim_start_matches("left").trim_start_matches("right");
    let core = if side.is_some() && core == n { &n[1..] } else { core };
    let part = if core.contains("forearm") || core.contains("lowerarm") || core == "elbow" {
        "الساعد"
    } else if core.contains("shoulder") || core.contains("collar") || core.contains("clavicle") {
        "الكتف"
    } else if core.contains("upleg") || core.contains("thigh") || core.contains("upperleg") || core.contains("hip") && side.is_some() {
        "الفخذ"
    } else if core.contains("arm") || core.contains("uparm") {
        "العضد"
    } else if core.contains("hand") || core.contains("wrist") {
        "الكف"
    } else if core.contains("toe") {
        "الأصابع"
    } else if core.contains("foot") || core.contains("ankle") {
        "القدم"
    } else if core.contains("leg") || core.contains("shin") || core.contains("knee") {
        "الساق"
    } else if core.contains("neck") {
        return Some("الرقبة".into());
    } else if core.contains("head") {
        return Some("الراس".into());
    } else if core.contains("chest") || core.contains("spine1") || core.contains("spine2") {
        return Some("الصدر".into());
    } else if core.contains("spine") || core.contains("abdomen") {
        return Some("العمود".into());
    } else if core.contains("hips") || core.contains("pelvis") || core == "hip" || core == "root" {
        return Some("الحوض".into());
    } else {
        return None;
    };
    side.map(|s| format!("{part} {s}"))
}

/// أقل دوران من اتجاه لاتجاه
fn between(a: V3, b: V3) -> M {
    let (a, b) = (norm(a), norm(b));
    let c = cross(a, b);
    let s = len(c);
    if s < 1e-6 {
        return if dot(a, b) > 0.0 { I } else { I.turned([0.0, 0.0, 1.0], std::f32::consts::PI) };
    }
    I.turned(mul(c, 1.0 / s), s.atan2(dot(a, b)))
}

impl Scene {
    pub fn import_bvh(&mut self, file: &str, data: &[u8]) -> Result<(), String> {
        let motion = parse(&String::from_utf8_lossy(data))?;
        let points = rest_points(&motion);
        let ys = points.iter().zip(&motion.joints).flat_map(|(p, j)| [Some(p[1]), j.end.map(|e| p[1] + e[1])]).flatten();
        let (lo, hi) = ys.fold((f32::MAX, f32::MIN), |a, y| (a.0.min(y), a.1.max(y)));
        let scale = 2.0 / (hi - lo).max(1e-3);
        // مطابقة بالأسماء إذا عندنا هيكل
        let map: Vec<Option<usize>> = motion.joints.iter().map(|j| {
            self.rig.bones.iter().position(|b| b.name == j.name).or_else(|| arabic(&j.name).and_then(|n| self.rig.bones.iter().position(|b| b.name == n)))
        }).collect();
        let retarget = map.iter().flatten().count() >= 3;
        if !retarget {
            if !self.rig.bones.is_empty() {
                return Err("أسماء عظام الملف ما تطابق الهيكل الموجود. امسح الهيكل حتى ينستورد هيكل الملف".into());
            }
            for (i, j) in motion.joints.iter().enumerate() {
                let head = mul(sub(points[i], [0.0, lo, 0.0]), scale);
                let kids: Vec<usize> = (0..motion.joints.len()).filter(|&k| motion.joints[k].parent == Some(i)).collect();
                let tail = if let Some(&k) = kids.first() {
                    let sum = kids.iter().fold([0.0; 3], |s, &k| add(s, points[k]));
                    let avg = mul(sum, 1.0 / kids.len() as f32);
                    let p = if kids.len() > 1 { avg } else { points[k] };
                    mul(sub(p, [0.0, lo, 0.0]), scale)
                } else {
                    add(head, mul(j.end.unwrap_or([0.0, 0.1 / scale, 0.0]), scale))
                };
                let tail = if dist(head, tail) < 1e-4 { add(head, [0.0, 0.05, 0.0]) } else { tail };
                self.rig.bones.push(Bone { name: j.name.clone(), parent: j.parent, head, tail, segments: 1, ease_in: 1.0, ease_out: 1.0, radius: 0.1, ..Default::default() });
            }
        }
        let map: Vec<Option<usize>> = if retarget { map } else { (0..motion.joints.len()).map(Some).collect() };
        self.rig.pose.resize(self.rig.bones.len(), Pose::default());
        // تصحيح اختلاف وضع الراحة (T مقابل A)
        let fix: Vec<M> = motion.joints.iter().enumerate().map(|(i, j)| {
            let Some(b) = map[i] else { return I };
            if !retarget {
                return I;
            }
            let dir = (0..motion.joints.len()).find(|&k| motion.joints[k].parent == Some(i)).map(|k| motion.joints[k].offset).or(j.end);
            let b = &self.rig.bones[b];
            dir.filter(|d| len(*d) > 1e-6).map_or(I, |d| between(sub(b.tail, b.head), d))
        }).collect();
        let name = file.rsplit(['/', '\\']).next().unwrap_or("حركة").trim_end_matches(".bvh").to_string();
        self.rig.actions.push(Action::new(name));
        let act = self.rig.actions.len() - 1;
        self.rig.action = act;
        // 24 إطار بالثانية
        let total = ((motion.frames.len() - 1) as f32 * motion.time * 24.0).round().clamp(1.0, 2400.0) as u32;
        let rests: Vec<M> = self.rig.bones.iter().map(|b| M { t: [0.0; 3], ..rig::rest(b) }).collect();
        // أقرب أب مربوط لكل عظم
        let mut first_root: Option<V3> = None;
        let hip_scale = map[0].map_or(scale, |b| if retarget { self.rig.bones[b].head[1].abs().max(0.1) / (points[0][1] - lo).abs().max(1e-3) } else { scale });
        for f in 0..=total {
            let src = ((f as f32 / 24.0 / motion.time.max(1e-5)).round() as usize).min(motion.frames.len() - 1);
            let (local, root) = sample(&motion, &motion.frames[src]);
            let mut global: Vec<M> = Vec::with_capacity(local.len());
            for (i, j) in motion.joints.iter().enumerate() {
                global.push(j.parent.map_or(local[i], |p| global[p].mul(&local[i])));
            }
            // دوران كل عظم عندنا بالنسبة لوضع راحته
            let mut delta: Vec<Option<M>> = vec![None; self.rig.bones.len()];
            for (i, b) in map.iter().enumerate() {
                if let Some(b) = *b {
                    delta[b] = Some(global[i].mul(&fix[i]));
                }
            }
            let start = *first_root.get_or_insert(root);
            for b in 0..self.rig.bones.len() {
                let Some(d) = delta[b] else { continue };
                let mut p = self.rig.bones[b].parent;
                let mut parent = I;
                while let Some(x) = p {
                    if let Some(dp) = delta[x] {
                        parent = dp;
                        break;
                    }
                    p = self.rig.bones[x].parent;
                }
                let r = rests[b].inverse().mul(&parent.inverse()).mul(&d).mul(&rests[b]);
                for (k, v) in r.euler().into_iter().enumerate() {
                    self.rig.actions[act].channel(Target { kind: 0, id: b as u32, prop: 3 + k as u8 }).set(f as f32, v);
                }
            }
            if let Some(b) = map[0] {
                let moved = if retarget { sub(root, start) } else { sub(root, points[0]) };
                let loc = rests[b].inverse().dir(mul(moved, hip_scale));
                for (k, v) in loc.into_iter().enumerate() {
                    self.rig.actions[act].channel(Target { kind: 0, id: b as u32, prop: k as u8 }).set(f as f32, v);
                }
            }
        }
        // المفاتيح الكثيفة خطية حتى ما تترنح
        for c in &mut self.rig.actions[act].channels {
            for k in &mut c.keys {
                k.interp = 1;
            }
        }
        self.stage.end = total;
        self.stage.frame = 0;
        self.animate(0.0);
        self.update_pose();
        Ok(())
    }
}
