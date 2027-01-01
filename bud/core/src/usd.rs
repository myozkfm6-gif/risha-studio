//! قارئ USD: النصي (usda) والثنائي (usdc) وأرشيف آبل (usdz).
use crate::math::*;
use crate::readers::*;
use std::collections::HashMap;

#[derive(Clone, Debug)]
enum Val { Nums(Vec<f32>), Words(Vec<String>), Paths(Vec<String>) }
impl Val {
    fn nums(&self) -> &[f32] { if let Val::Nums(v) = self { v } else { &[] } }
    fn words(&self) -> &[String] { match self { Val::Words(v) | Val::Paths(v) => v, _ => &[] } }
}
#[derive(Default)]
struct Prim { kind: String, attrs: HashMap<String, Val>, kids: Vec<String>, over: bool }
type Stage = HashMap<String, Prim>;

pub fn read(data: &[u8], files: &Files) -> Result<Pack, String> {
    if data.starts_with(b"PK") {
        let mut inner = unzip(data)?; let i = inner.iter().position(|f| ["usdc", "usda", "usd"].contains(&ext(&f.0).as_str())).ok_or("ملف USDZ ما بيه مشهد")?;
        let (_, body) = inner.swap_remove(i); return read(&body, &inner);
    }
    let stage = if data.starts_with(b"PXR-USDC") { Crate::open(data).ok_or("ملف USDC تالف أو إصداره غير مدعوم")? } else { let t = String::from_utf8_lossy(data); if !t.trim_start().starts_with("#usda") { return Err("ملف USD تالف".into()); } text(&t).ok_or("ملف USDA تالف")? };
    build(&stage, files)
}

// ───── النصي ─────
fn text(s: &str) -> Option<Stage> {
    #[derive(PartialEq, Clone, Debug)] enum T { W(String), S(String), A(String), P(String), C(char) }
    let mut t = vec![]; let b: Vec<char> = s.chars().collect(); let mut i = 0;
    while i < b.len() { let c = b[i];
        if c == '#' { while i < b.len() && b[i] != '\n' { i += 1; } }
        else if c == '"' || c == '\'' { let tri = b.get(i + 1) == Some(&c) && b.get(i + 2) == Some(&c); i += if tri { 3 } else { 1 }; let mut o = String::new(); while i < b.len() && !(b[i] == c && (!tri || (b.get(i + 1) == Some(&c) && b.get(i + 2) == Some(&c)))) { if b[i] == '\\' { i += 1; } if let Some(x) = b.get(i) { o.push(*x); } i += 1; } i += if tri { 3 } else { 1 }; t.push(T::S(o)); }
        else if c == '@' { let n = b[i..].iter().take_while(|x| **x == '@').count(); let n = if n >= 3 { 3 } else { 1 }; i += n; let s = i; while i < b.len() && b[i] != '@' { i += 1; } t.push(T::A(b[s..i].iter().collect())); i += n; }
        else if c == '<' { let s = i + 1; while i < b.len() && b[i] != '>' { i += 1; } t.push(T::P(b[s..i].iter().collect())); i += 1; }
        else if "(){}[]=,;".contains(c) { t.push(T::C(c)); i += 1; } else if c.is_whitespace() { i += 1; }
        else { let s = i; while i < b.len() && !b[i].is_whitespace() && !"(){}[]=,;\"@<#".contains(b[i]) { i += 1; } if i == s { i += 1; } else { t.push(T::W(b[s..i].iter().collect())); } } }
    fn skip(t: &[T], i: &mut usize, a: char, b: char) { let mut d = 0; while *i < t.len() { if t[*i] == T::C(a) { d += 1; } else if t[*i] == T::C(b) { d -= 1; if d == 0 { *i += 1; return; } } *i += 1; } }
    fn value(t: &[T], i: &mut usize) -> Option<Val> {
        let (mut n, mut w, mut p, mut d) = (vec![], vec![], vec![], 0);
        loop { match t.get(*i)? { T::C('[' | '(') => d += 1, T::C(']' | ')') => d -= 1, T::C(',' ) => {} T::C(_) => break, T::W(s) => match s.parse::<f32>() { Ok(v) if !s.starts_with(['i', 'n', 'N']) => n.push(v), _ => w.push(s.clone()) }, T::S(s) | T::A(s) => w.push(s.clone()), T::P(s) => p.push(s.clone()) } *i += 1; if d <= 0 { break; } }
        Some(if !p.is_empty() { Val::Paths(p) } else if !w.is_empty() { Val::Words(w) } else { Val::Nums(n) })
    }
    fn prim(t: &[T], i: &mut usize, parent: &str, st: &mut Stage, depth: usize) -> Option<()> {
        if depth > 200 { return None; }
        let mut kind = String::new(); while let Some(T::W(w)) = t.get(*i) { kind = w.clone(); *i += 1; }
        let T::S(name) = t.get(*i)? else { return None }; let path = format!("{parent}/{name}"); *i += 1;
        if t.get(*i) == Some(&T::C('(')) { skip(t, i, '(', ')'); } if t.get(*i)? != &T::C('{') { return None; } *i += 1;
        st.entry(parent.to_string()).or_default().kids.push(path.clone()); st.entry(path.clone()).or_default().kind = kind;
        while *i < t.len() { match &t[*i] {
            T::C('}') => { *i += 1; return Some(()); }
            T::W(w) if w == "def" || w == "over" || w == "class" => { let over = w != "def"; *i += 1; let at = st.get(&path)?.kids.len(); prim(t, i, &path, st, depth + 1)?; if over { if let Some(k) = st.get(&path).and_then(|p| p.kids.get(at).cloned()) { st.get_mut(&k)?.over = true; } } }
            T::W(w) if w == "variantSet" => { *i += 1; while *i < t.len() && t[*i] != T::C('{') { *i += 1; } skip(t, i, '{', '}'); }
            T::W(_) => { let mut name = String::new(); while let Some(x) = t.get(*i) { match x { T::W(w) => { name = w.clone(); *i += 1; } T::C('[') if t.get(*i + 1) == Some(&T::C(']')) => *i += 2, _ => break } }
                if t.get(*i) == Some(&T::C('=')) { *i += 1; if t.get(*i) == Some(&T::C('{')) { skip(t, i, '{', '}'); } else { let v = value(t, i)?; st.get_mut(&path)?.attrs.insert(name.clone(), v); } }
                if t.get(*i) == Some(&T::C('(')) { let s = *i; skip(t, i, '(', ')'); if let Some(k) = t[s..*i].windows(3).find(|w| w[0] == T::W("interpolation".into())) { if let T::S(v) = &k[2] { st.get_mut(&path)?.attrs.insert(format!("{name}:how"), Val::Words(vec![v.clone()])); } } } }
            _ => *i += 1,
        } } Some(())
    }
    let mut st = Stage::new(); st.entry(String::new()).or_default(); let mut i = 0;
    if t.get(i) == Some(&T::C('(')) { let s = i; skip(&t, &mut i, '(', ')'); if let Some(k) = t[s..i].windows(3).find(|w| w[0] == T::W("upAxis".into())) { if let T::S(v) = &k[2] { st.get_mut("")?.attrs.insert("upAxis".into(), Val::Words(vec![v.clone()])); } } }
    while i < t.len() { if matches!(&t[i], T::W(w) if w == "def" || w == "over" || w == "class") { let live = t[i] == T::W("def".into()); i += 1; let at = st.get("")?.kids.len(); prim(&t, &mut i, "", &mut st, 0)?; if !live { st.get_mut("")?.kids.truncate(at); } } else { i += 1; } }
    Some(st)
}

// ───── الثنائي (Crate) ─────
fn lz4(d: &[u8], out: &mut Vec<u8>, most: usize) -> Option<()> {
    let mut i = 0; let base = out.len();
    while i < d.len() {
        let t = d[i]; i += 1; let more = |n: usize, i: &mut usize| -> Option<usize> { let mut n = n; if n == 15 { loop { let b = *d.get(*i)?; *i += 1; n += b as usize; if b != 255 { break; } } } Some(n) };
        let n = more((t >> 4) as usize, &mut i)?; out.extend(d.get(i..i.checked_add(n)?)?); i += n; if i >= d.len() { break; }
        let off = u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize; i += 2; let n = more((t & 15) as usize, &mut i)? + 4; if off == 0 || off > out.len() - base || out.len() - base + n > most { return None; }
        let s = out.len() - off; for k in 0..n { out.push(out[s + k]); }
    } Some(())
}
fn fast(d: &[u8], most: usize) -> Option<Vec<u8>> { if most > 1 << 30 { return None; } let mut o = vec![]; let n = *d.first()?; if n == 0 { lz4(&d[1..], &mut o, most)?; } else { let mut i = 1; for _ in 0..n { let s = u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize; i += 4; lz4(d.get(i..i.checked_add(s)?)?, &mut o, most)?; i += s; } } Some(o) }
/// أعداد مضغوطة بالفروقات
fn ints(d: &[u8], n: usize, wide: bool) -> Option<Vec<i64>> {
    let w = if wide { 8 } else { 4 }; let raw = fast(d, n.checked_mul(w + 1)?.checked_add(64)?)?; let int = |at: usize, n: usize| -> Option<i64> { let b = raw.get(at..at + n)?; Some(match n { 1 => b[0] as i8 as i64, 2 => i16::from_le_bytes([b[0], b[1]]) as i64, 4 => i32::from_le_bytes(b.try_into().ok()?) as i64, _ => i64::from_le_bytes(b.try_into().ok()?) }) };
    let common = int(0, w)?; let mut at = w + (n * 2).div_ceil(8); let (mut o, mut p) = (Vec::with_capacity(n), 0i64);
    for i in 0..n { let c = raw.get(w + i / 4)? >> (i % 4 * 2) & 3; let d = if c == 0 { common } else { let s = if wide { [2, 4, 8] } else { [1, 2, 4] }[c as usize - 1]; let v = int(at, s)?; at += s; v }; p = p.wrapping_add(d); if !wide { p = p as i32 as i64; } o.push(p); } Some(o)
}
fn half(h: u16) -> f32 { let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as u32, (h & 1023) as u32); let v = if e == 0 { m as f32 / 16_777_216.0 } else if e == 31 { f32::INFINITY } else { f32::from_bits((e + 112) << 23 | m << 13) }; if s == 1 { -v } else { v } }
struct Crate<'a> { d: &'a [u8], new: u8, tokens: Vec<String>, strings: Vec<u32>, paths: Vec<String> }
impl<'a> Crate<'a> {
    fn u64(&self, i: usize) -> Option<usize> { Some(u64::from_le_bytes(self.d.get(i..i.checked_add(8)?)?.try_into().ok()?) as usize) }
    fn u32(&self, i: usize) -> Option<u32> { Some(u32::from_le_bytes(self.d.get(i..i.checked_add(4)?)?.try_into().ok()?)) }
    fn pack(&self, i: &mut usize, n: usize) -> Option<Vec<i64>> { let s = self.u64(*i)?; *i += 8; let v = ints(self.d.get(*i..i.checked_add(s)?)?, n, false)?; *i += s; Some(v) }
    fn open(d: &'a [u8]) -> Option<Stage> {
        let mut c = Crate { d, new: *d.get(9)?, tokens: vec![], strings: vec![], paths: vec![] }; if d[8] != 0 || c.new < 4 { return None; }
        let toc = c.u64(16)?; let mut sec: HashMap<String, usize> = HashMap::new(); for k in 0..c.u64(toc)?.min(64) { let s = toc + 8 + k * 32; sec.insert(String::from_utf8_lossy(d.get(s..s + 16)?).trim_end_matches('\0').to_string(), c.u64(s + 16)?); }
        let cap = d.len().saturating_mul(300).max(1 << 16); // ما يصير العدد أكبر من المعقول
        let s = *sec.get("TOKENS")?; let raw = fast(d.get(s + 24..(s + 24).checked_add(c.u64(s + 16)?)?)?, c.u64(s + 8)?.min(1 << 28))?; c.tokens = raw.split(|b| *b == 0).map(|b| String::from_utf8_lossy(b).into_owned()).collect();
        let s = *sec.get("STRINGS")?; for k in 0..c.u64(s)?.min(cap) { c.strings.push(c.u32(s + 8 + k * 4)?); }
        let mut i = *sec.get("FIELDS")?; let n = c.u64(i)?; if n > cap { return None; } i += 8; let names = c.pack(&mut i, n)?; let s = c.u64(i)?; let reps: Vec<u64> = fast(d.get(i + 8..(i + 8).checked_add(s)?)?, n * 8)?.chunks_exact(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())).collect();
        let mut i = *sec.get("FIELDSETS")?; let n = c.u64(i)?; if n > cap { return None; } i += 8; let sets = c.pack(&mut i, n)?;
        let mut i = *sec.get("PATHS")?; let total = c.u64(i)?; let n = c.u64(i + 8)?; if n > cap || total > cap { return None; } i += 16; let (at, el, jump) = (c.pack(&mut i, n)?, c.pack(&mut i, n)?, c.pack(&mut i, n)?);
        c.paths = vec![String::new(); total]; let mut todo = vec![(0usize, None::<String>)]; let mut steps = 0;
        while let Some((mut k, mut parent)) = todo.pop() { loop { steps += 1; if steps > n + 1 { return None; } if k >= n { break; } let me = match &parent { None => String::new(), Some(p) => { let e = el[k]; let t = c.tokens.get(e.unsigned_abs() as usize)?; if e < 0 { format!("{p}.{t}") } else { format!("{p}/{t}") } } }; *c.paths.get_mut(at[k] as usize)? = me.clone(); let j = jump[k]; let (child, next) = (j > 0 || j == -1, j >= 0); if child { if next { todo.push((k + j as usize, parent.clone())); } parent = Some(me); } else if !next { break; } if parent.is_none() { break; } k += 1; } }
        let mut i = *sec.get("SPECS")?; let n = c.u64(i)?; if n > cap { return None; } i += 8; let (sp, sf, sk) = (c.pack(&mut i, n)?, c.pack(&mut i, n)?, c.pack(&mut i, n)?);
        let mut st = Stage::new(); st.entry(String::new()).or_default();
        for k in 0..n {
            let path = c.paths.get(sp[k] as usize)?.clone(); let mut f: HashMap<&str, u64> = HashMap::new(); let mut s = sf[k] as usize; while let Some(&x) = sets.get(s).filter(|x| **x >= 0 && **x != u32::MAX as i64) { f.insert(c.tokens.get(*names.get(x as usize)? as usize)?, *reps.get(x as usize)?); s += 1; }
            match sk[k] {
                6 => { if let Some((p, _)) = path.rsplit_once('/') { st.entry(p.to_string()).or_default().kids.push(path.clone()); } let p = st.entry(path).or_default(); p.kind = f.get("typeName").and_then(|r| c.value(*r)).and_then(|v| v.words().first().cloned()).unwrap_or_default(); p.over = f.get("specifier").is_some_and(|r| r & 0xff != 0); }
                7 => { if let Some(v) = f.get("upAxis").and_then(|r| c.value(*r)) { st.entry(String::new()).or_default().attrs.insert("upAxis".into(), v); } }
                1 | 8 => { let Some((p, name)) = path.rsplit_once('.') else { continue }; let a = &mut st.entry(p.to_string()).or_default().attrs;
                    if let Some(v) = f.get("default").and_then(|r| c.value(*r)) { a.insert(name.into(), v); } else if let Some(v) = f.get("timeSamples").and_then(|r| c.sample(*r)) { a.insert(name.into(), v); }
                    if let Some(v) = f.get("interpolation").and_then(|r| c.value(*r)) { a.insert(format!("{name}:how"), v); }
                    if let Some(v) = f.get("connectionPaths").and_then(|r| c.value(*r)) { a.insert(format!("{name}.connect"), v); } if let Some(v) = f.get("targetPaths").and_then(|r| c.value(*r)) { a.insert(name.into(), v); } }
                _ => {}
            }
        }
        Some(st)
    }
    /// أول لقطة من القيم المتحركة
    fn sample(&self, r: u64) -> Option<Val> { let at = (r & 0xffff_ffff_ffff) as usize; let at = at.checked_add(self.u64(at)?)?; let at2 = at.checked_add(8)?; let at3 = at2.checked_add(self.u64(at2)?)?; (self.u64(at3)? > 0).then_some(())?; self.value(self.u64(at3 + 8)? as u64) }
    fn value(&self, r: u64) -> Option<Val> {
        let (array, inline, squeezed, kind, pay) = (r >> 63 & 1 == 1, r >> 62 & 1 == 1, r >> 61 & 1 == 1, (r >> 48 & 0xff) as u8, r & 0xffff_ffff_ffff); let mut at = pay as usize; let token = |i: u32| self.tokens.get(i as usize).cloned(); let string = |i: u32| token(*self.strings.get(i as usize)?);
        // (نوع الرقم، كم رقم)
        let shape = match kind { 1 | 2 => ('b', 1), 3 => ('i', 1), 4 => ('u', 1), 5 | 6 => ('l', 1), 7 => ('h', 1), 8 => ('f', 1), 9 => ('d', 1), 13 => ('d', 4), 14 => ('d', 9), 15 => ('d', 16), 16 => ('d', 4), 17 => ('f', 4), 18 => ('h', 4), 19 => ('d', 2), 20 => ('f', 2), 21 => ('h', 2), 22 => ('i', 2), 23 => ('d', 3), 24 => ('f', 3), 25 => ('h', 3), 26 => ('i', 3), 27 => ('d', 4), 28 => ('f', 4), 29 => ('h', 4), 30 => ('i', 4), _ => (' ', 0) };
        let size = |c: char| match c { 'b' => 1, 'h' => 2, 'd' | 'l' => 8, _ => 4 }; let num = |c: char, b: &[u8]| -> f32 { match c { 'b' => b[0] as f32, 'h' => half(u16::from_le_bytes([b[0], b[1]])), 'i' => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 'u' => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32, 'f' => f32::from_le_bytes([b[0], b[1], b[2], b[3]]), 'l' => i64::from_le_bytes(b.try_into().unwrap_or_default()) as f32, _ => f64::from_le_bytes(b.try_into().unwrap_or_default()) as f32 } };
        if array {
            if pay == 0 { return Some(if shape.1 > 0 { Val::Nums(vec![]) } else { Val::Words(vec![]) }); } if self.new < 5 { at += 4; } let n = if self.new < 7 { at += 4; self.u32(at - 4)? as usize } else { at += 8; self.u64(at - 8)? }; if n > self.d.len().saturating_mul(300) { return None; }
            return match kind { 10 | 12 => (0..n).map(|k| string(self.u32(at + k * 4)?)).collect::<Option<Vec<_>>>().map(Val::Words).or_else(|| (0..n).map(|k| token(self.u32(at + k * 4)?)).collect::<Option<Vec<_>>>().map(Val::Words)), 11 => (0..n).map(|k| token(self.u32(at + k * 4)?)).collect::<Option<Vec<_>>>().map(Val::Words), _ if shape.1 == 0 => None,
                _ => { let (c, k) = shape; if squeezed && n >= 16 { let pack = |at: usize, wide| -> Option<Vec<i64>> { let s = self.u64(at)?; ints(self.d.get(at + 8..(at + 8).checked_add(s)?)?, n, wide) }; if "iul".contains(c) { return Some(Val::Nums(pack(at, c == 'l')?.iter().map(|v| if c == 'u' { *v as u32 as f32 } else { *v as f32 }).collect())); } let code = *self.d.get(at)?; if code == b'i' { return Some(Val::Nums(pack(at + 1, false)?.iter().map(|v| *v as f32).collect())); } let m = self.u32(at + 1)? as usize; let z = size(c); let lut: Vec<f32> = self.d.get(at + 5..(at + 5).checked_add(m.checked_mul(z)?)?)?.chunks_exact(z).map(|b| num(c, b)).collect(); return Some(Val::Nums(pack(at + 5 + m * z, false)?.iter().map(|i| lut.get(*i as usize).copied()).collect::<Option<_>>()?)); }
                    let z = size(c); Some(Val::Nums(self.d.get(at..at.checked_add(n.checked_mul(k * z)?)?)?.chunks_exact(z).map(|b| num(c, b)).collect())) } };
        }
        let low = pay as u32; let b = low.to_le_bytes();
        match kind { 10 => string(low).map(|s| Val::Words(vec![s])), 11 | 12 => token(low).map(|s| Val::Words(vec![s])),
            34 | 32 => { let h = *self.d.get(at)?; at += 1; let mut o = vec![]; for bit in [2u8, 4, 32, 64, 8, 16] { if h & bit != 0 { let n = self.u64(at)?; at += 8; for k in 0..n.min(10_000) { let i = self.u32(at + k * 4)?; if bit != 8 && bit != 16 { o.push(if kind == 34 { self.paths.get(i as usize)?.clone() } else { token(i)? }); } } at += n.checked_mul(4)?; } } Some(if kind == 34 { Val::Paths(o) } else { Val::Words(o) }) }
            42..=44 => Some(Val::Nums(vec![low as f32])), _ if shape.1 == 0 => None,
            _ if inline => Some(Val::Nums(match (shape, kind) { (_, 1..=4) => vec![if shape.0 == 'i' { low as i32 as f32 } else { low as f32 }], (('h', 1), _) => vec![half(low as u16)], ((_, 1), _) => vec![f32::from_bits(low)], (_, 13..=15) => { let n = (kind - 11) as usize; (0..n * n).map(|i| if i % (n + 1) == 0 { b[i / (n + 1)] as i8 as f32 } else { 0.0 }).collect() } ((_, n), _) => b[..n.min(4)].iter().map(|v| *v as i8 as f32).collect() })),
            _ => { let (c, k) = shape; let z = size(c); Some(Val::Nums(self.d.get(at..at.checked_add(k * z)?)?.chunks_exact(z).map(|b| num(c, b)).collect())) } }
    }
}

// ───── المشهد ─────
fn build(st: &Stage, files: &Files) -> Result<Pack, String> {
    let mut pack = Pack::default(); let mut mats: HashMap<String, u32> = HashMap::new();
    let up = if st.get("").and_then(|r| r.attrs.get("upAxis")).and_then(|v| v.words().first()).is_some_and(|a| a == "Z") { Z_UP } else { ONE };
    let attr = |p: &str, k: &str| st.get(p).and_then(|x| x.attrs.get(k));
    let bind = |p: &str| attr(p, "material:binding").or_else(|| attr(p, "material:binding:preview")).and_then(|v| v.words().first().cloned());
    fn below(st: &Stage, p: &str, out: &mut Vec<String>) { if out.len() > 500 { return; } for k in st.get(p).map_or(&[][..], |x| &x.kids) { out.push(k.clone()); below(st, k, out); } }
    let mut material = |path: &str, pack: &mut Pack| -> u32 {
        if let Some(i) = mats.get(path) { return *i; }
        let mut m = Mat::new(path, [0.8; 3]); let mut list = vec![]; below(st, path, &mut list);
        if let Some(s) = list.iter().find(|s| attr(s, "info:id").is_some_and(|v| v.words().first().is_some_and(|w| w == "UsdPreviewSurface"))) {
            let one = |k: &str| attr(s, k).and_then(|v| v.nums().first().copied()); if let Some(c) = attr(s, "inputs:diffuseColor").map(|v| v.nums()).filter(|c| c.len() == 3) { m.color = [c[0], c[1], c[2]]; } if let Some(c) = attr(s, "inputs:emissiveColor").map(|v| v.nums()).filter(|c| c.len() == 3) { m.glow = [c[0], c[1], c[2]]; }
            m.metal = one("inputs:metallic").unwrap_or(0.0); m.rough = one("inputs:roughness").unwrap_or(0.5); m.alpha = one("inputs:opacity").unwrap_or(1.0);
            if let Some(t) = attr(s, "inputs:diffuseColor.connect").and_then(|v| v.words().first()).map(|t| t.rsplit_once('.').map_or(t.as_str(), |x| x.0).to_string()) { if let Some(im) = attr(&t, "inputs:file").and_then(|f| f.words().first()).and_then(|f| decode_image(beside(files, f)?)) { pack.images.push(im); m.image = Some(pack.images.len() - 1); m.color = [1.0; 3]; } }
        }
        pack.mats.push(m); let i = pack.mats.len() as u32 - 1; mats.insert(path.into(), i); i
    };
    let local = |p: &Prim| -> M { let mut m = ONE; let Some(order) = p.attrs.get("xformOpOrder") else { return m }; for o in order.words() { let (back, name) = o.strip_prefix("!invert!").map_or((false, o.as_str()), |n| (true, n)); let Some(v) = p.attrs.get(name).map(|v| v.nums()).filter(|v| !v.is_empty()) else { continue }; let k = name.split(':').nth(1).unwrap_or(""); let sgn = if back { -1.0 } else { 1.0 }; let ax = |i: usize, a: f32| spin([f32::from(i == 0), f32::from(i == 1), f32::from(i == 2)], a.to_radians() * sgn);
        let x = match (k, v.len()) { ("transform", 16) => { let mut t = ONE; for i in 0..3 { for j in 0..4 { t[i][j] = v[j * 4 + i]; } } t } ("translate", 3) => shift([v[0] * sgn, v[1] * sgn, v[2] * sgn]), ("scale", 3) => scale(if back { [1.0 / v[0], 1.0 / v[1], 1.0 / v[2]] } else { [v[0], v[1], v[2]] }), ("orient", 4) => quat_wxyz([v[0], v[1] * sgn, v[2] * sgn, v[3] * sgn]), ("rotateX", 1) => ax(0, v[0]), ("rotateY", 1) => ax(1, v[0]), ("rotateZ", 1) => ax(2, v[0]),
            (r, 3) if r.starts_with("rotate") => { let o: Vec<usize> = r[6..].bytes().map(|b| (b.saturating_sub(b'X') as usize).min(2)).collect(); if o.len() == 3 && !back { mm(&ax(o[2], v[o[2]]), &mm(&ax(o[1], v[o[1]]), &ax(o[0], v[o[0]]))) } else { ONE } } _ => ONE }; m = mm(&m, &x); } m };
    let mut todo: Vec<(String, M, Option<String>, usize)> = st.get("").map_or(vec![], |r| r.kids.iter().rev().map(|k| (k.clone(), up, None, 0)).collect());
    while let Some((path, m, bound, d)) = todo.pop() {
        let Some(p) = st.get(&path).filter(|p| !p.over && d < 200 && pack.pieces.len() < 5000) else { continue };
        if ["Material", "Shader", "GeomSubset", "SkelAnimation"].contains(&p.kind.as_str()) || p.attrs.get("visibility").is_some_and(|v| v.words().first().is_some_and(|w| w == "invisible")) || p.attrs.get("purpose").is_some_and(|v| v.words().first().is_some_and(|w| w == "proxy" || w == "guide")) { continue; }
        let m = mm(&m, &local(p)); let bound = bind(&path).or(bound);
        for k in p.kids.iter().rev() { todo.push((k.clone(), m, bound.clone(), d + 1)); }
        if p.kind != "Mesh" { continue; }
        let n = |k: &str| p.attrs.get(k).map_or(&[][..], |v| v.nums());
        // الاسم المفهوم يكون عادةً على العقدة الأم إذا شايلة مجسم واحد
        let title = path.rsplit_once('/').filter(|(up, _)| st.get(*up).is_some_and(|u| u.kind == "Xform" && u.kids.iter().filter(|k| st.get(*k).is_some_and(|k| k.kind == "Mesh")).count() == 1)).map_or(path.as_str(), |x| x.0).rsplit('/').next().unwrap_or("مستورد").to_string();
        let mut q = Piece { name: title, pos: n("points").chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(), ..Default::default() };
        let (counts, idx) = (n("faceVertexCounts"), n("faceVertexIndices")); let whole = bound.as_ref().map(|b| material(b, &mut pack)); let mut of = vec![whole; counts.len()];
        for s in p.kids.iter().filter(|k| st.get(*k).is_some_and(|x| x.kind == "GeomSubset")) { if let Some(b) = bind(s) { let i = material(&b, &mut pack); for f in attr(s, "indices").map_or(&[][..], |v| v.nums()) { if let Some(x) = of.get_mut(*f as usize) { *x = Some(i); } } } }
        let uv_name = ["primvars:st", "primvars:UVMap", "primvars:st0", "primvars:st1", "primvars:uv"].into_iter().map(String::from).find(|k| p.attrs.contains_key(k)).or_else(|| { let mut v: Vec<&String> = p.attrs.iter().filter(|a| a.0.starts_with("primvars:") && !a.0.contains("indices") && !a.0.ends_with(":how") && !a.0.contains("isplay") && !a.0.contains("ormal") && a.1.nums().len() == idx.len() * 2 && !idx.is_empty()).map(|a| a.0).collect(); v.sort(); v.first().map(|s| s.to_string()) });
        let (st_v, st_i) = uv_name.as_ref().map_or((&[][..], &[][..]), |k| (n(k), n(&format!("{k}:indices")))); let entries = if st_i.is_empty() { st_v.len() / 2 } else { st_i.len() }; let by_point = uv_name.as_ref().and_then(|k| attr(&path, &format!("{k}:how"))).and_then(|v| v.words().first().cloned()).map_or(entries == q.pos.len() && entries != idx.len(), |h| h == "vertex" || h == "varying");
        let tint = n("primvars:displayColor"); let ti = n("primvars:displayColor:indices"); let tint: Vec<V3> = if ti.is_empty() { tint.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect() } else { ti.iter().filter_map(|i| tint.get(*i as usize * 3..*i as usize * 3 + 3)).map(|c| [c[0], c[1], c[2]]).collect() };
        if tint.len() == q.pos.len() { q.color = tint; } else if tint.len() == 1 && whole.is_none() { pack.mats.push(Mat::new(&path, tint[0])); of = vec![Some(pack.mats.len() as u32 - 1); counts.len()]; } else if tint.len() == idx.len() && !idx.is_empty() { q.color = vec![[1.0; 3]; q.pos.len()]; for (k, i) in idx.iter().enumerate() { if let Some(c) = q.color.get_mut(*i as usize) { *c = tint[k]; } } }
        let left = p.attrs.get("orientation").is_some_and(|v| v.words().first().is_some_and(|w| w == "leftHanded")); let mut at = 0;
        for (f, c) in counts.iter().enumerate() { let c = *c as usize; let Some(v) = idx.get(at..at + c) else { break }; let mut v: Vec<u32> = v.iter().map(|x| *x as u32).collect(); let mut t: Vec<[f32; 2]> = (0..c).filter_map(|k| { let e = if by_point { v[k] as usize } else { at + k }; let e = if st_i.is_empty() { e } else { *st_i.get(e)? as usize }; st_v.get(e * 2..e * 2 + 2).map(|u| [u[0], u[1]]) }).collect(); at += c; if left { v.reverse(); t.reverse(); } q.face(&v, &t, of[f]); }
        q.place(&m); pack.pieces.push(q);
    }
    if pack.pieces.is_empty() { return Err("ماكو مجسمات بالملف".into()); }
    Ok(pack)
}
