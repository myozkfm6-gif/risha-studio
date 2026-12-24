//! ملفات Maya النصية (‎.ma‎): الهيكل والجلد (skinCluster) والأجسام والمواد والصور → شخصية ريشة.
//! نقرا وضع الربط المحفوظ بالملف نفسه، فما نحتاج نشغّل عقد مايا (constraints وIK وسكربتات).

use super::fbx::{flatten, MeshData, Scene3D, Tri};
use crate::raster::Rgba;
use super::Imported;
use std::collections::{HashMap, HashSet};

pub fn is_ma(b: &[u8]) -> bool { b.starts_with(b"//Maya ASCII") }

/// أمر واحد: كلماته (النصوص بين علامات اقتباس تنفك).
fn commands<'a>(s: &'a str, mut f: impl FnMut(&[&'a str])) {
    let b = s.as_bytes();
    let mut i = 0;
    let mut w: Vec<&'a str> = vec![];
    while i < b.len() {
        match b[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b';' => { if !w.is_empty() { f(&w); w.clear(); } i += 1; }
            b'/' if b.get(i + 1) == Some(&b'/') => while i < b.len() && b[i] != b'\n' { i += 1; },
            b'"' => {
                let a = i + 1; i = a;
                while i < b.len() && b[i] != b'"' { if b[i] == b'\\' { i += 1; } i += 1; }
                let e = i.min(b.len());
                w.push(s.get(a..e).unwrap_or(""));
                i = e + 1;
            }
            _ => {
                let a = i;
                while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | b';' | b'"') { i += 1; }
                w.push(s.get(a..i).unwrap_or(""));
            }
        }
    }
    if !w.is_empty() { f(&w); }
}

#[derive(Default)]
struct Node { kind: String, parent: String, order: usize,
    vt: Vec<[f64; 3]>, ed: Vec<[i64; 2]>, uv: Vec<[f64; 2]>, faces: Vec<(Vec<i64>, Vec<i64>)>,
    wl: HashMap<usize, Vec<(usize, f64)>>, pm: HashMap<usize, [f64; 16]>, gm: Option<[f64; 16]>,
    color: Option<[f64; 3]>, file: String, comps: Vec<(usize, usize)>, gcl: HashMap<usize, Vec<(usize, usize)>>,
    t: [f64; 3], r: [f64; 3], s: Option<[f64; 3]>, jo: [f64; 3], ro: i64, inter: bool, hidden: bool }

fn last(n: &str) -> &str { n.rsplit('|').next().unwrap_or(n) }
/// «عقدة.خاصية» → (عقدة، خاصية)
fn plug(p: &str) -> (&str, &str) { let p = last(p); p.split_once('.').unwrap_or((p, "")) }
/// «‎.vt[3:9]‎» → أول رقم بعد الاسم
fn index_of(a: &str) -> usize { a.split_once('[').and_then(|x| x.1.split([':', ']']).next()).and_then(|x| x.parse().ok()).unwrap_or(0) }
fn comp_ranges(v: &[&str]) -> Vec<(usize, usize)> {
    v.iter().filter_map(|c| c.strip_prefix("f[")).filter_map(|c| {
        let c = c.trim_end_matches(']');
        if c == "*" { return Some((0, usize::MAX)); }
        let (a, b) = c.split_once(':').unwrap_or((c, c));
        Some((a.parse().ok()?, b.parse().ok()?))
    }).collect()
}

type M4 = [f64; 16]; // مصفوفة مايا: صفوف، النقطة تنضرب من اليسار
const ID: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
fn mul(a: &M4, b: &M4) -> M4 { let mut r = [0.0; 16]; for i in 0..4 { for j in 0..4 { for k in 0..4 { r[i * 4 + j] += a[i * 4 + k] * b[k * 4 + j]; } } } r }
fn pt(m: &M4, p: [f64; 3]) -> [f64; 3] { [0, 1, 2].map(|j| p[0] * m[j] + p[1] * m[4 + j] + p[2] * m[8 + j] + m[12 + j]) }
fn rot(v: [f64; 3], order: i64) -> M4 {
    let one = |ax: usize| -> M4 {
        let (s, c) = v[ax].to_radians().sin_cos();
        let (a, b) = [(1, 2), (2, 0), (0, 1)][ax];
        let mut m = ID; m[a * 4 + a] = c; m[a * 4 + b] = s; m[b * 4 + a] = -s; m[b * 4 + b] = c; m
    };
    let o = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1], [1, 0, 2], [2, 1, 0]][order.clamp(0, 5) as usize];
    mul(&mul(&one(o[0]), &one(o[1])), &one(o[2]))
}
/// مكان أصل المحاور قبل المصفوفة المعكوسة: p·M = 0 (مكان العظمة وقت الربط من bindPreMatrix)
fn origin_of_inverse(m: &M4) -> Option<[f64; 3]> {
    let a = |i: usize, j: usize| m[i * 4 + j];
    let det = a(0, 0) * (a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) - a(0, 1) * (a(1, 0) * a(2, 2) - a(1, 2) * a(2, 0)) + a(0, 2) * (a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0));
    if det.abs() < 1e-12 { return None; }
    let inv = [
        [(a(1, 1) * a(2, 2) - a(1, 2) * a(2, 1)) / det, (a(0, 2) * a(2, 1) - a(0, 1) * a(2, 2)) / det, (a(0, 1) * a(1, 2) - a(0, 2) * a(1, 1)) / det],
        [(a(1, 2) * a(2, 0) - a(1, 0) * a(2, 2)) / det, (a(0, 0) * a(2, 2) - a(0, 2) * a(2, 0)) / det, (a(0, 2) * a(1, 0) - a(0, 0) * a(1, 2)) / det],
        [(a(1, 0) * a(2, 1) - a(1, 1) * a(2, 0)) / det, (a(0, 1) * a(2, 0) - a(0, 0) * a(2, 1)) / det, (a(0, 0) * a(1, 1) - a(0, 1) * a(1, 0)) / det]];
    let t = [m[12], m[13], m[14]];
    Some([0, 1, 2].map(|j| -(t[0] * inv[0][j] + t[1] * inv[1][j] + t[2] * inv[2][j])))
}

fn udim(name: &str) -> Option<(String, u32)> {
    // «Body_BaseColor.1001.png» → (Body_BaseColor.، 1001)
    let stem = name.rsplit_once('.').map_or(name, |x| x.0);
    let n = stem.get(stem.len().checked_sub(4)?..)?;
    let t: u32 = n.parse().ok()?;
    (1001..=1999).contains(&t).then(|| (stem[..stem.len() - 4].to_lowercase(), t))
}
fn base(p: &str) -> &str { p.rsplit(['/', '\\']).next().unwrap_or(p) }

pub fn import(title: &str, bytes: &[u8], files: &HashMap<String, Vec<u8>>) -> Result<Imported, String> {
    let text = String::from_utf8_lossy(bytes);
    let mut nodes: HashMap<String, Node> = HashMap::new();
    let mut cur = String::new();
    let (mut src_of, mut dst_of): (HashMap<String, Vec<String>>, HashMap<String, Vec<String>>) = Default::default();
    let mut z_up = false;
    commands(&text, |w| {
        let num = |v: &[&str]| -> Vec<f64> { v.iter().filter_map(|x| x.parse().ok()).collect() };
        match w[0] {
            "upAxis" => z_up |= w.contains(&"z"),
            "createNode" => {
                let flag = |f: &str| w.iter().position(|x| *x == f).and_then(|i| w.get(i + 1)).copied().unwrap_or("");
                cur = last(flag("-n")).to_string();
                let order = nodes.len();
                let kind = w.get(1).copied().unwrap_or("");
                let n = nodes.entry(cur.clone()).or_default();
                // نفس الاسم مرتين: نبقي الأولى إذا هي عظمة أو جسم
                if n.kind.is_empty() { *n = Node { kind: kind.into(), parent: last(flag("-p")).into(), order, ..Default::default() }; }
            }
            "select" => cur.clear(),
            "connectAttr" => {
                let a: Vec<&str> = w[1..].iter().copied().filter(|x| !x.starts_with('-')).collect();
                if a.len() < 2 { return; }
                let (s, d) = (last(a[0]).to_string(), last(a[1]).to_string());
                src_of.entry(d.clone()).or_default().push(s.clone());
                dst_of.entry(s).or_default().push(d);
            }
            "setAttr" => {
                let Some(n) = nodes.get_mut(&cur) else { return };
                let Some(ai) = w.iter().position(|x| x.starts_with('.')) else { return };
                let a = w[ai];
                let mut v = &w[ai + 1..];
                let mut ty = "";
                while v.first().map_or(false, |x| x.starts_with('-') && x.len() > 1 && x.as_bytes()[1].is_ascii_alphabetic()) { if v[0] == "-type" { ty = v.get(1).copied().unwrap_or(""); } v = &v[2.min(v.len())..]; }
                let _ = ty;
                let key = a.split('[').next().unwrap_or(a);
                match key {
                    ".vt" => { let i0 = index_of(a); let x = num(v); if n.vt.len() < i0 + x.len() / 3 && i0 < 20_000_000 { n.vt.resize(i0 + x.len() / 3, [0.0; 3]); } for (k, c) in x.chunks_exact(3).enumerate() { n.vt[i0 + k] = [c[0], c[1], c[2]]; } }
                    ".ed" => for c in num(v).chunks_exact(3) { n.ed.push([c[0] as i64, c[1] as i64]); },
                    ".uvst" if a.contains(".uvsp") && a.starts_with(".uvst[0]") => for c in num(v).chunks_exact(2) { n.uv.push([c[0], c[1]]); },
                    ".fc" => {
                        let mut i = 0;
                        while i < v.len() {
                            let cnt = |k: usize| v.get(k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
                            let ints = |a: usize, c: usize| -> Vec<i64> { v.get(a..(a + c).min(v.len())).unwrap_or(&[]).iter().filter_map(|x| x.parse().ok()).collect() };
                            match v[i] {
                                "f" => { let c = cnt(i + 1); n.faces.push((ints(i + 2, c), vec![])); i += 2 + c; }
                                "h" | "mc" | "mf" | "fc" => { let c = if v[i] == "mc" { let c = cnt(i + 2); i += 1; c } else { cnt(i + 1) }; i += 2 + c; }
                                "mu" => { let (set, c) = (cnt(i + 1), cnt(i + 2)); if set == 0 { if let Some(f) = n.faces.last_mut() { if f.1.is_empty() { f.1 = ints(i + 3, c); } } } i += 3 + c; }
                                _ => i += 1,
                            }
                        }
                    }
                    ".wl" => {
                        let i0 = index_of(a);
                        if a.contains("].w[") {
                            // وزن مفرد: ‎.wl[5].w[80:81]‎
                            let j0 = a.rsplit_once(".w[").map(|x| index_of(&format!("[{}", x.1))).unwrap_or(0);
                            for (k, x) in num(v).into_iter().enumerate() { n.wl.entry(i0).or_default().push((j0 + k, x)); }
                        } else if a.ends_with(".w") {
                            let x = num(v); let (mut p, mut k) = (0, i0);
                            while p < x.len() { let c = x[p] as usize; let e = (p + 1 + 2 * c).min(x.len()); n.wl.insert(k, x[p + 1..e].chunks_exact(2).map(|c| (c[0] as usize, c[1])).collect()); p = p + 1 + 2 * c; k += 1; }
                        }
                    }
                    ".pm" => { let x = num(v); if x.len() == 16 { n.pm.insert(index_of(a), x.try_into().unwrap()); } }
                    ".gm" => { let x = num(v); if x.len() == 16 { n.gm = x.try_into().ok(); } }
                    ".c" | ".base_color" | ".bc" | ".color" => { let x = num(v); if x.len() == 3 { n.color = Some([x[0], x[1], x[2]]); } }
                    ".ftn" => n.file = v.first().copied().unwrap_or("").into(),
                    ".ic" => n.comps = comp_ranges(v),
                    ".iog" if a.ends_with(".gcl") => { let k = a.split_once(".og").map(|x| index_of(x.1)).unwrap_or(0); n.gcl.insert(k, comp_ranges(v)); }
                    ".t" => { let x = num(v); if x.len() == 3 { n.t = [x[0], x[1], x[2]]; } }
                    ".r" => { let x = num(v); if x.len() == 3 { n.r = [x[0], x[1], x[2]]; } }
                    ".s" => { let x = num(v); if x.len() == 3 { n.s = Some([x[0], x[1], x[2]]); } }
                    ".jo" => { let x = num(v); if x.len() == 3 { n.jo = [x[0], x[1], x[2]]; } }
                    ".ro" => n.ro = v.first().and_then(|x| x.parse().ok()).unwrap_or(0),
                    ".io" => n.inter = v.first() == Some(&"yes"),
                    ".v" => n.hidden = v.first() == Some(&"no"),
                    _ => {}
                }
            }
            _ => {}
        }
    });
    let srcs = |p: &str| src_of.get(p).cloned().unwrap_or_default();

    // ───── العظام: كل مفصل يحرك جلد، ومكانه من مصفوفة الربط ─────
    let mut skins: Vec<&String> = nodes.iter().filter(|(_, n)| n.kind == "skinCluster" && !n.wl.is_empty()).map(|x| x.0).collect();
    skins.sort_by_key(|k| nodes[*k].order);
    // جسم الجلد: نتبع التوصيلات لورا لحد ما نوصل للشكل الأصلي (قبل التشويه)
    let mut by_node: HashMap<&str, Vec<&str>> = HashMap::new();
    for (d, ss) in &src_of { let dn = plug(d).0; for s in ss { by_node.entry(dn).or_default().push(plug(s).0); } }
    let orig_of = |skin: &str| -> Option<String> {
        let mut q: Vec<String> = srcs(&format!("{skin}.orggeom[0]")).into_iter().chain(srcs(&format!("{skin}.ip[0].ig"))).map(|p| plug(&p).0.to_string()).collect();
        let mut seen = HashSet::new();
        let mut i = 0;
        while i < q.len() && i < 200 {
            let n = q[i].clone(); i += 1;
            if !seen.insert(n.clone()) { continue; }
            match nodes.get(&n) { Some(x) if x.kind == "mesh" && !x.vt.is_empty() => return Some(n), Some(x) if x.kind == "nurbsSurface" || x.kind == "nurbsCurve" => return None, _ => {} }
            if let Some(v) = by_node.get(n.as_str()) { q.extend(v.iter().map(|s| s.to_string())); }
        }
        None
    };
    let mut place: HashMap<String, [f64; 3]> = HashMap::new();
    let mut work: Vec<(String, Option<String>)> = vec![]; // (الشكل الأصلي، الجلد)
    for sk in &skins {
        let Some(m) = orig_of(sk) else { continue };
        if work.iter().any(|(x, _)| *x == m) { continue; }
        let n = &nodes[*sk];
        for (i, pm) in &n.pm { if let Some(j) = srcs(&format!("{sk}.ma[{i}]")).first() { let j = plug(j).0.to_string(); if let Some(p) = origin_of_inverse(pm) { place.entry(j).or_insert(p); } } }
        work.push((m, Some((*sk).clone())));
    }
    // أجسام ظاهرة بدون جلد (نظارة، زر...)
    let hidden = |n: &str| { let mut c = n.to_string(); let mut k = 0; loop { let Some(x) = nodes.get(&c) else { return false }; if x.hidden { return true; } if x.parent.is_empty() || k > 200 { return false; } c = x.parent.clone(); k += 1; } };
    {
        let used: HashSet<String> = work.iter().map(|x| nodes[&x.0].parent.clone()).collect();
        let mut extra: Vec<&String> = nodes.iter().filter(|(k, n)| n.kind == "mesh" && !n.inter && !n.vt.is_empty() && !n.faces.is_empty() && !used.contains(&n.parent) && !hidden(k)).map(|x| x.0).collect();
        extra.sort_by_key(|k| nodes[*k].order);
        for e in extra { work.push((e.clone(), None)); }
    }
    if work.is_empty() { return Err("ملف مايا هذا ما بيه جسم (mesh) نكدر نرسمه. إذا هو إضاءة أو كامرة بس، افتح ملف الشخصية نفسه.".into()); }
    let world = |n: &str| -> M4 {
        let mut m = ID; let mut c = n.to_string(); let mut k = 0;
        while let Some(x) = nodes.get(&c) {
            if x.kind != "mesh" {
                let s = x.s.unwrap_or([1.0; 3]);
                let mut sm = ID; sm[0] = s[0]; sm[5] = s[1]; sm[10] = s[2];
                let mut l = mul(&sm, &rot(x.r, x.ro));
                if x.kind == "joint" { l = mul(&l, &rot(x.jo, 0)); }
                l[12] = x.t[0]; l[13] = x.t[1]; l[14] = x.t[2];
                m = mul(&m, &l);
            }
            if x.parent.is_empty() || k > 500 { break; }
            c = x.parent.clone(); k += 1;
        }
        m
    };
    let mut names: Vec<String> = place.keys().cloned().collect();
    let depth = |n: &str| { let mut d = 0; let mut c = n; while let Some(x) = nodes.get(c) { if x.parent.is_empty() || d > 500 { break; } c = &x.parent; d += 1; } d };
    names.sort_by_key(|n| (depth(n), nodes.get(n).map_or(0, |x| x.order)));
    let mut notes = vec![];
    if names.is_empty() {
        // مجسم بدون هيكل: عظمة وحدة تحركه كله
        names.push("root".into()); place.insert("root".into(), [0.0; 3]);
        notes.push("المجسم ما بيه هيكل عظمي، فانفتح بعظمة وحدة. تكدر تبني عظامه من «استوديو العظام»".into());
    }
    let bidx: HashMap<String, usize> = names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    let up_bone = |n: &str| -> Option<usize> { let mut c = nodes.get(n)?.parent.clone(); let mut k = 0; while let Some(x) = nodes.get(&c) { if let Some(i) = bidx.get(&c) { return Some(*i); } if x.parent.is_empty() || k > 500 { break; } c = x.parent.clone(); k += 1; } None };
    let mut bparent: Vec<Option<usize>> = names.iter().map(|n| up_bone(n)).collect();
    // هياكل متفرقة (وجه بملفات سيطرة منفصلة): ننطيها أقرب عظمة من الهيكل الأكبر
    {
        let root_of = |bp: &Vec<Option<usize>>, mut i: usize| { let mut k = 0; while let Some(p) = bp[i] { i = p; k += 1; if k > 500 { break; } } i };
        let mut size: HashMap<usize, usize> = HashMap::new();
        for i in 0..names.len() { *size.entry(root_of(&bparent, i)).or_default() += 1; }
        let main = size.iter().max_by_key(|x| (*x.1, usize::MAX - x.0)).map(|x| *x.0).unwrap_or(0);
        let body: Vec<usize> = (0..names.len()).filter(|i| root_of(&bparent, *i) == main).collect();
        for r in size.keys().copied().filter(|r| *r != main).collect::<Vec<_>>() {
            let p = place[&names[r]];
            bparent[r] = body.iter().copied().min_by(|a, b| { let d = |i: usize| { let q = place[&names[i]]; (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>() }; d(*a).partial_cmp(&d(*b)).unwrap() });
        }
        // ترتيب الأب قبل الابن بعد الوصل
        let dep = |i: usize| { let mut d = 0; let mut c = i; while let Some(p) = bparent[c] { d += 1; c = p; if d > 500 { break; } } d };
        let mut ord: Vec<usize> = (0..names.len()).collect();
        ord.sort_by_key(|i| (dep(*i), *i));
        let mut at = vec![0; ord.len()]; for (n, o) in ord.iter().enumerate() { at[*o] = n; }
        bparent = ord.iter().map(|o| bparent[*o].map(|p| at[p])).collect();
        names = ord.iter().map(|o| names[*o].clone()).collect();
    }
    // عظام مساعدة فوق عظمتها بالضبط (legScale فوق thigh): ندمجها حتى تبقى سلسلة الرجل فخذ ← ساق ← قدم
    let size = { let (mut a, mut b) = ([f64::MAX; 3], [f64::MIN; 3]); for p in names.iter().map(|n| place[n]) { for k in 0..3 { a[k] = a[k].min(p[k]); b[k] = b[k].max(p[k]); } } (0..3).map(|k| b[k] - a[k]).fold(0.0, f64::max) };
    let gap = |a: &str, b: &str| { let (p, q) = (place[a], place[b]); (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt() };
    let kids = |bp: &Vec<Option<usize>>, i: usize| -> Vec<usize> { (0..bp.len()).filter(|c| bp[*c] == Some(i)).collect() };
    let mut alias: HashMap<String, String> = HashMap::new();
    for i in 0..names.len() {
        if bparent[i].is_none() { continue; }
        let k = kids(&bparent, i);
        if k.len() == 1 && gap(&names[i], &names[k[0]]) < size * 0.002 { alias.insert(names[i].clone(), names[k[0]].clone()); bparent[k[0]] = bparent[i]; bparent[i] = Some(i); }
    }
    {
        let keep: Vec<usize> = (0..names.len()).filter(|i| bparent[*i] != Some(*i)).collect();
        let mut at = vec![0; names.len()]; for (n, o) in keep.iter().enumerate() { at[*o] = n; }
        bparent = keep.iter().map(|o| bparent[*o].map(|p| at[p])).collect();
        names = keep.iter().map(|o| names[*o].clone()).collect();
    }
    // قبعة أو شعر معلگ بالجذر (مايا تربطه بقيود ما نقراها): ننطيه أقرب عظمة من الجسم حتى يتحرك وياه
    let facey = |i: usize| kids(&bparent, i).iter().any(|c| { let c = names[*c].to_lowercase(); c.contains("jaw") || c.starts_with("eye") });
    let head = (0..names.len()).find(|i| names[*i].to_lowercase() == "head").or_else(|| (0..names.len()).find(|i| facey(*i)));
    if let Some(root) = (0..names.len()).find(|i| bparent[*i].is_none()) {
        let under = |a: usize| -> Vec<usize> { let mut v = vec![a]; let mut i = 0; while i < v.len() { v.extend(kids(&bparent, v[i])); i += 1; } v };
        let ks = kids(&bparent, root);
        if ks.len() > 1 {
            let main = ks.iter().copied().max_by_key(|k| under(*k).len()).unwrap();
            let body = under(main);
            let of_head: Vec<usize> = head.map(|h| under(h)).unwrap_or_default();
            let mut moves = vec![];
            for k in ks { if k == main { continue; }
                let near = body.iter().copied().min_by(|a, b| gap(&names[*a], &names[k]).partial_cmp(&gap(&names[*b], &names[k])).unwrap()).unwrap();
                // أقرب عظمة وجه (حاجب، جفن) تعني الراس نفسه
                let mut p = near; if let Some(h) = head { if of_head.contains(&near) { p = h; } }
                moves.push((k, p));
            }
            for (k, p) in moves { bparent[k] = Some(p); }
        }
    }
    if let Some(h) = head { if !names.iter().any(|n| n.to_lowercase() == "head") { alias.insert(names[h].clone(), "head".into()); names[h] = "head".into(); let p = alias.iter().find(|x| x.1 == "head").map(|x| place[x.0]); if let Some(p) = p { place.insert("head".into(), p); } } }
    {
        // ترتيب الأب قبل الابن بعد النقل
        let dep = |i: usize| { let mut d = 0; let mut c = i; while let Some(p) = bparent[c] { d += 1; c = p; if d > 500 { break; } } d };
        let mut ord: Vec<usize> = (0..names.len()).collect(); ord.sort_by_key(|i| (dep(*i), *i));
        let mut at = vec![0; ord.len()]; for (n, o) in ord.iter().enumerate() { at[*o] = n; }
        bparent = ord.iter().map(|o| bparent[*o].map(|p| at[p])).collect();
        names = ord.iter().map(|o| names[*o].clone()).collect();
    }
    let mut bidx: HashMap<String, usize> = names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
    for (a, b) in &alias { let mut t = b; let mut k = 0; while let Some(n) = alias.get(t) { t = n; k += 1; if k > 50 { break; } } if let Some(i) = bidx.get(t).copied() { bidx.insert(a.clone(), i); } }
    let axes = |p: [f64; 3]| if z_up { [p[0], p[2], -p[1]] } else { p };

    // ───── المواد والصور ─────
    let find_file = |path: &str| -> Option<&String> { let b = base(path).to_lowercase(); files.keys().find(|k| base(k).to_lowercase() == b) };
    // صورة المادة: نتبع توصيلات لونها لورا لحد عقدة صورة
    let tex_file = |mat: &str| -> Option<String> {
        let mut q: Vec<String> = [".c", ".base_color", ".bc", ".color"].iter().flat_map(|a| srcs(&format!("{mat}{a}"))).map(|p| plug(&p).0.to_string()).collect();
        let mut i = 0;
        while i < q.len() && i < 60 { let n = q[i].clone(); i += 1; let Some(x) = nodes.get(&n) else { continue }; if x.kind == "file" && !x.file.is_empty() { return Some(x.file.clone()); } if let Some(v) = by_node.get(n.as_str()) { for s in v { if !q.iter().any(|y| y == s) { q.push(s.to_string()); } } } }
        None
    };
    // لوحة ألوان مشتركة (UDIM): صورة وحدة مقسومة على مربعات، يستعملها الجسم كله
    let shared: Option<String> = nodes.iter().filter(|(_, n)| matches!(n.kind.as_str(), "aiStandardSurface" | "standardSurface" | "lambert" | "blinn" | "phong")).filter_map(|(k, _)| tex_file(k)).find(|f| udim(base(f)).is_some() && find_file(f).is_some());
    let mut textures: Vec<Rgba> = vec![];
    let mut loaded: HashMap<String, Option<usize>> = HashMap::new();
    let mut missing: HashSet<String> = HashSet::new();
    let mut load = |k: &String, notes: &mut Vec<String>| -> Option<usize> {
        *loaded.entry(k.clone()).or_insert_with(|| match super::raster::decode_any(&files[k]) {
            Ok(img) => { textures.push(shrink(img, 1024)); Some(textures.len() - 1) }
            Err(e) => { notes.push(format!("صورة {}: {e}", base(k))); None }
        })
    };
    let mut meshes: Vec<MeshData> = vec![];
    for (mn, sk) in &work {
        let m = &nodes[mn];
        let nv = m.vt.len();
        let mut w: Vec<Vec<(usize, f64)>> = vec![vec![]; nv];
        let wm = match sk { Some(s) => nodes[s].gm.unwrap_or_else(|| world(&m.parent)), None => world(&m.parent) };
        if let Some(s) = sk {
            let mut inf: HashMap<usize, Option<usize>> = HashMap::new();
            for (v, ws) in &nodes[s].wl { if *v < nv { for (i, x) in ws { if *x <= 0.0 { continue; } if let Some(b) = *inf.entry(*i).or_insert_with(|| srcs(&format!("{s}.ma[{i}]")).first().and_then(|p| bidx.get(plug(p).0).copied())) { w[*v].push((b, *x)); } } } }
        }
        let own = { let mut c = m.parent.as_str(); let mut k = 0; loop { if let Some(i) = bidx.get(c) { break *i; } match nodes.get(c) { Some(x) if !x.parent.is_empty() && k < 500 => { c = &x.parent; k += 1; } _ => break 0 } } };
        for x in w.iter_mut() { if x.is_empty() { x.push((own, 1.0)); } }
        let pos: Vec<[f64; 3]> = m.vt.iter().map(|p| axes(pt(&wm, *p))).collect();
        // الشكل الظاهر (نفس الأب) هو الي مربوطة عليه المواد
        let shapes: Vec<&String> = nodes.iter().filter(|(_, n)| n.kind == "mesh" && n.parent == m.parent).map(|x| x.0).collect();
        let mut face_mat: Vec<usize> = vec![0; m.faces.len()];
        let mut mats: Vec<String> = vec![String::new()];
        for sh in &shapes {
            let pre = format!("{sh}.iog");
            for (p, ds) in dst_of.iter().filter(|(p, _)| p.starts_with(&pre)) {
                for d in ds {
                    let (sg, at) = plug(d); if !at.starts_with("dsm") { continue; }
                    let Some(mat) = srcs(&format!("{sg}.ss")).first().map(|x| plug(x).0.to_string()) else { continue };
                    let mi = mats.len(); mats.push(mat);
                    let og = p.split_once(".og").map(|x| index_of(x.1));
                    let ranges: Vec<(usize, usize)> = match og {
                        None => vec![(0, usize::MAX)],
                        Some(k) => m_or(&nodes, sh, k).or_else(|| {
                            let gid = [format!("{sh}.iog.og[{k}].gid"), format!("{sh}.iog[0].og[{k}].gid")].iter().find_map(|x| srcs(x).first().cloned())?;
                            dst_of.get(&gid)?.iter().find_map(|d| { let (g, at) = plug(d); (at == "gi" && nodes.get(g).map_or(false, |n| n.kind == "groupParts")).then(|| nodes[g].comps.clone()) })
                        }).unwrap_or_default(),
                    };
                    for (a, b) in ranges { for f in a..=b.min(m.faces.len().saturating_sub(1)) { if f < face_mat.len() { face_mat[f] = mi; } } }
                }
            }
        }
        // (مادة، مربع UDIM) → لون وصورة
        let mut key: HashMap<(usize, u32), usize> = HashMap::new();
        let (mut tex, mut colors) = (vec![], vec![]);
        let mut tris = vec![];
        for (fi, (es, us)) in m.faces.iter().enumerate() {
            let vs: Vec<usize> = es.iter().filter_map(|e| { let i = if *e >= 0 { *e } else { -*e - 1 } as usize; m.ed.get(i).map(|x| x[if *e >= 0 { 0 } else { 1 }] as usize) }).collect();
            if vs.len() < 3 || vs.len() != es.len() || vs.iter().any(|v| *v >= nv) { continue; }
            let uv = |k: usize| us.get(k).and_then(|u| m.uv.get(*u as usize)).copied().unwrap_or([0.0, 0.0]);
            let c = (0..vs.len()).fold([0.0; 2], |a, k| { let u = uv(k); [a[0] + u[0] / vs.len() as f64, a[1] + u[1] / vs.len() as f64] });
            let tile = 1001 + c[0].floor().clamp(0.0, 9.0) as u32 + 10 * c[1].floor().clamp(0.0, 90.0) as u32;
            let mi = face_mat[fi];
            let slot = *key.entry((mi, tile)).or_insert_with(|| {
                let own = if mats[mi].is_empty() { None } else { tex_file(&mats[mi]) };
                let mut ti = None;
                for f in own.iter().chain(shared.iter()) {
                    let k = match udim(base(f)) {
                        Some((stem, _)) => files.keys().find(|k| udim(base(k)).map_or(false, |(s, t)| s == stem && t == tile)).or_else(|| if own.is_some() { find_file(f) } else { None }),
                        None => find_file(f),
                    };
                    match k { Some(k) => { ti = load(k, &mut notes); if ti.is_some() { break; } } None => { missing.insert(base(f).to_string()); } }
                }
                tex.push(ti);
                colors.push(nodes.get(&mats[mi]).and_then(|n| n.color).unwrap_or([0.6, 0.6, 0.6]).map(|c| c.clamp(0.0, 1.0).powf(1.0 / 2.2)));
                tex.len() - 1
            });
            for k in 1..vs.len() - 1 { tris.push(Tri { v: [vs[0], vs[k], vs[k + 1]], uv: [uv(0), uv(k), uv(k + 1)], mat: slot }); }
        }
        if !tris.is_empty() { meshes.push(MeshData { pos, w, tris, tex, colors }); }
    }
    if meshes.is_empty() { return Err("ملف مايا: الأجسام الي بيه فارغة".into()); }
    if !missing.is_empty() { let mut v: Vec<String> = missing.into_iter().collect(); v.sort(); v.truncate(4); notes.push(format!("صور ألوان ناقصة من الحزمة ({})؛ استعملنا لون المادة", v.join("، "))); }
    if nodes.values().any(|n| n.kind.starts_with("animCurveT")) { notes.push("مفاتيح حركة مايا مربوطة على أدوات سيطرة مايا (Rig) وما تنقرا. إذا تريد الحركة نفسها: من مايا سوّي Bake وصدّر FBX".into()); }
    let joints = vec![names.iter().map(|n| axes(place[n])).collect()];
    flatten("Maya (شخصية ثلاثية الأبعاد)", title, Scene3D { names, bparent, joints, fps: 24.0, meshes, textures, notes })
}

fn m_or(nodes: &HashMap<String, Node>, sh: &str, k: usize) -> Option<Vec<(usize, usize)>> { nodes.get(sh)?.gcl.get(&k).filter(|v| !v.is_empty()).cloned() }

/// نصغّر صور الألوان الكبيرة (2K/4K) حتى ما تاكل ذاكرة الموبايل؛ الشخصية تنرسم بأقل من هالدقة.
pub(super) fn shrink(img: Rgba, max: u32) -> Rgba {
    let k = (img.w.max(img.h) + max - 1) / max;
    if k <= 1 { return img; }
    let (w, h) = (img.w / k, img.h / k);
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h { for x in 0..w { for c in 0..4 {
        let mut s = 0u32;
        for j in 0..k { for i in 0..k { s += img.px[(((y * k + j) * img.w + x * k + i) * 4 + c) as usize] as u32; } }
        px[((y * w + x) * 4 + c) as usize] = (s / (k * k)) as u8;
    } } }
    Rgba { w, h, px }
}
