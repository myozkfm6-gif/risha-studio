//! معادلات الحركة (Expressions مثل Nemo/After Effects): معادلة صغيرة تحسب قيمة لكل إطار وتنحفظ مفاتيح.
//! المتغيرات: t (الوقت بالثواني)، f (رقم الإطار)، fps. الدوال: sin cos tan abs sqrt floor round min max
//! clamp noise(x) wiggle(تردد، قوة) pi. العمليات: + - * / ^ % وأقواس.

pub struct Ctx { pub t: f32, pub f: f32, pub fps: f32, pub seed: u32 }

#[derive(Debug, Clone)]
enum Tok { Num(f32), Id(String), Op(char) }

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0; let mut out = vec![];
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() { i += 1; continue; }
        if ch.is_ascii_digit() || ch == '.' {
            let st = i; while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
            out.push(Tok::Num(c[st..i].iter().collect::<String>().parse().map_err(|_| "رقم غلط")?)); continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let st = i; while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') { i += 1; }
            out.push(Tok::Id(c[st..i].iter().collect::<String>().to_lowercase())); continue;
        }
        if "+-*/^%(),".contains(ch) { out.push(Tok::Op(ch)); i += 1; continue; }
        return Err(format!("حرف مو مفهوم: {ch}"));
    }
    Ok(out)
}

fn hash(n: i64, seed: u32) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9E37_79B1) ^ seed.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A_2D39); x ^= x >> 15;
    x as f32 / u32::MAX as f32 * 2.0 - 1.0
}
/// ضجيج ناعم (قيمة بين -1 و1 تتغير بسلاسة).
pub fn noise(x: f32, seed: u32) -> f32 {
    let i = x.floor(); let k = x - i; let k = k * k * (3.0 - 2.0 * k);
    hash(i as i64, seed) * (1.0 - k) + hash(i as i64 + 1, seed) * k
}

struct P<'a> { t: &'a [Tok], i: usize, cx: &'a Ctx }
impl<'a> P<'a> {
    fn peek(&self) -> Option<&Tok> { self.t.get(self.i) }
    fn op(&mut self, c: char) -> bool { if matches!(self.peek(), Some(Tok::Op(x)) if *x == c) { self.i += 1; true } else { false } }
    fn expr(&mut self) -> Result<f32, String> {
        let mut v = self.term()?;
        loop { if self.op('+') { v += self.term()?; } else if self.op('-') { v -= self.term()?; } else { return Ok(v); } }
    }
    fn term(&mut self) -> Result<f32, String> {
        let mut v = self.unary()?;
        loop {
            if self.op('*') { v *= self.unary()?; } else if self.op('/') { let d = self.unary()?; v = if d == 0.0 { 0.0 } else { v / d }; }
            else if self.op('%') { let d = self.unary()?; v = if d == 0.0 { 0.0 } else { v.rem_euclid(d) }; } else { return Ok(v); }
        }
    }
    fn unary(&mut self) -> Result<f32, String> { if self.op('-') { Ok(-self.unary()?) } else if self.op('+') { self.unary() } else { self.pow() } }
    fn pow(&mut self) -> Result<f32, String> { let b = self.atom()?; if self.op('^') { Ok(b.powf(self.unary()?)) } else { Ok(b) } }
    fn args(&mut self) -> Result<Vec<f32>, String> {
        let mut a = vec![];
        if self.op(')') { return Ok(a); }
        loop { a.push(self.expr()?); if self.op(')') { return Ok(a); } if !self.op(',') { return Err("ناقص فارزة أو قوس".into()); } }
    }
    fn atom(&mut self) -> Result<f32, String> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => { self.i += 1; Ok(n) }
            Some(Tok::Op('(')) => { self.i += 1; let v = self.expr()?; if !self.op(')') { return Err("ناقص قوس".into()); } Ok(v) }
            Some(Tok::Id(id)) => {
                self.i += 1;
                if self.op('(') {
                    let a = self.args()?;
                    let g = |k: usize| a.get(k).copied().unwrap_or(0.0);
                    let need = |n: usize| if a.len() < n { Err(format!("{id} تحتاج {n}")) } else { Ok(()) };
                    return Ok(match id.as_str() {
                        "sin" => { need(1)?; g(0).sin() } "cos" => { need(1)?; g(0).cos() } "tan" => { need(1)?; g(0).tan() }
                        "abs" => { need(1)?; g(0).abs() } "sqrt" => { need(1)?; g(0).max(0.0).sqrt() }
                        "floor" => { need(1)?; g(0).floor() } "round" => { need(1)?; g(0).round() }
                        "min" => { need(2)?; g(0).min(g(1)) } "max" => { need(2)?; g(0).max(g(1)) }
                        "clamp" => { need(3)?; g(0).clamp(g(1).min(g(2)), g(1).max(g(2))) }
                        "noise" => { need(1)?; noise(g(0), self.cx.seed) }
                        // wiggle(تردد بالثانية، قوة): اهتزاز عشوائي ناعم مثل After Effects
                        "wiggle" => { need(2)?; noise(self.cx.t * g(0), self.cx.seed) * g(1) }
                        _ => return Err(format!("دالة مو معروفة: {id}")),
                    });
                }
                Ok(match id.as_str() {
                    "t" | "time" => self.cx.t, "f" | "frame" => self.cx.f, "fps" => self.cx.fps,
                    "pi" => std::f32::consts::PI,
                    _ => return Err(format!("اسم مو معروف: {id}")),
                })
            }
            _ => Err("المعادلة ناقصة".into()),
        }
    }
}

/// يحسب المعادلة لإطار.
pub fn eval(src: &str, cx: &Ctx) -> Result<f32, String> {
    let t = lex(src)?;
    let mut p = P { t: &t, i: 0, cx };
    let v = p.expr()?;
    if p.i != t.len() { return Err("بالمعادلة شي زايد".into()); }
    if !v.is_finite() { return Err("المعادلة تطلع رقم مو صالح".into()); }
    Ok(v)
}
