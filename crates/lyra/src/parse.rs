//! Lyra, the language of the apps of astraOS: from text to a tree.
//!
//!   app "Counter" {
//!       state count = 0
//!       window "Counter", width: 300, height: 200 {
//!           column(spacing: 12) {
//!               text("\(count)").font(48, .bold)
//!               button("Add") { count += 1 }
//!           }
//!       }
//!   }
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct Fault { pub file: String, pub line: u32, pub col: u32, pub what: String }
impl std::fmt::Display for Fault { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { if self.line == 0 { write!(f, "{}: {}", self.file, self.what) } else { write!(f, "{}:{}:{}: {}", self.file, self.line, self.col, self.what) } } }

#[derive(Clone, Debug, PartialEq)]
pub enum Tok { Num(f64), Str(Vec<Piece>), Color(u32), Id(String), Op(&'static str), Line, End }
#[derive(Clone, Debug, PartialEq)]
pub enum Piece { S(String), E(String, u32, u32) }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pos { pub line: u32, pub col: u32 }

const OPS: &[&str] = &["..=", "??=", "...", "..", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "+=", "-=", "*=", "/=", "%=", "->", "=>", "+", "-", "*", "/", "%", "=", "<", ">", "!", "?", ":", ",", ".", ";", "(", ")", "[", "]", "{", "}", "$", "|", "&"];

pub fn lex(src: &str, l0: u32, c0: u32) -> Result<Vec<(Tok, Pos)>, (Pos, String)> {
    let b: Vec<char> = src.chars().collect(); let (mut i, mut line, mut start) = (0usize, l0, 0isize - c0 as isize + 1); let mut o: Vec<(Tok, Pos)> = vec![]; let mut deep: Vec<char> = vec![];
    while i < b.len() {
        let c = b[i]; let p = Pos { line, col: (i as isize - start + 1).max(1) as u32 };
        if c == '\n' { if !matches!(deep.last(), Some('(' | '[')) && !matches!(o.last(), None | Some((Tok::Line, _))) { o.push((Tok::Line, p)); } i += 1; line += 1; start = i as isize; continue; }
        if c.is_whitespace() { i += 1; continue; }
        if c == '/' && b.get(i + 1) == Some(&'/') { while i < b.len() && b[i] != '\n' { i += 1; } continue; }
        if c == '/' && b.get(i + 1) == Some(&'*') { let mut n = 1; i += 2; while i < b.len() && n > 0 { if b[i] == '\n' { line += 1; start = i as isize + 1; } if b[i] == '*' && b.get(i + 1) == Some(&'/') { n -= 1; i += 2; } else if b[i] == '/' && b.get(i + 1) == Some(&'*') { n += 1; i += 2; } else { i += 1; } } continue; }
        if c.is_ascii_digit() {
            if c == '0' && matches!(b.get(i + 1), Some('x')) { let s = i + 2; i = s; while i < b.len() && b[i].is_ascii_hexdigit() { i += 1; } let t: String = b[s..i].iter().collect(); o.push((Tok::Num(u64::from_str_radix(&t, 16).map_err(|_| (p, "not a number".into()))? as f64), p)); continue; }
            let s = i; while i < b.len() && (b[i].is_ascii_digit() || b[i] == '_' || b[i] == '.' && b.get(i + 1).is_some_and(|x| x.is_ascii_digit()) && !b[s..i].contains(&'.')) { i += 1; } if i < b.len() && b[i] == 'e' && b.get(i + 1).is_some_and(|x| x.is_ascii_digit() || *x == '-') { i += 2; while i < b.len() && b[i].is_ascii_digit() { i += 1; } }
            let t: String = b[s..i].iter().filter(|c| **c != '_').collect(); o.push((Tok::Num(t.parse().map_err(|_| (p, "not a number".into()))?), p)); continue;
        }
        if c.is_alphabetic() || c == '_' { let s = i; while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_') { i += 1; } o.push((Tok::Id(b[s..i].iter().collect()), p)); continue; }
        if c == '#' { let s = i + 1; i = s; while i < b.len() && b[i].is_ascii_hexdigit() { i += 1; } let t: String = b[s..i].iter().collect(); let v = u32::from_str_radix(&t, 16).unwrap_or(0); o.push((Tok::Color(match t.len() { 6 => v << 8 | 0xff, 8 => v, 3 => { let k = |n: u32| (v >> (n * 4) & 15) * 17; k(2) << 24 | k(1) << 16 | k(0) << 8 | 0xff } _ => return Err((p, "a colour has 3, 6 or 8 digits: #ff0084".into())) }), p)); continue; }
        if c == '"' {
            let three = b.get(i + 1) == Some(&'"') && b.get(i + 2) == Some(&'"'); i += if three { 3 } else { 1 }; let mut v = vec![]; let mut s = String::new();
            loop {
                let Some(&c) = b.get(i) else { return Err((p, "this text has no end: a \" is missing".into())) };
                if three && c == '"' && b.get(i + 1) == Some(&'"') && b.get(i + 2) == Some(&'"') { i += 3; break; } if !three && c == '"' { i += 1; break; }
                if c == '\n' { if !three { return Err((p, "this text has no end: a \" is missing".into())); } line += 1; start = i as isize + 1; }
                if c == '\\' { i += 1; let e = b.get(i).copied().unwrap_or(' '); i += 1; match e { 'n' => s.push('\n'), 't' => s.push('\t'), 'r' => s.push('\r'), 'e' => s.push('\x1b'), '0' => s.push('\0'), '\n' => { line += 1; start = i as isize; }
                    'u' => { if b.get(i) == Some(&'{') { let a = i + 1; while i < b.len() && b[i] != '}' { i += 1; } let t: String = b[a..i].iter().collect(); i += 1; s.push(u32::from_str_radix(&t, 16).ok().and_then(char::from_u32).ok_or((p, "no such letter".to_string()))?); } }
                    '(' => { let a = i; let (l, k) = (line, (i as isize - start + 1) as u32); let mut n = 1; let mut q = false; while i < b.len() { match b[i] { '\\' if q => i += 1, '"' => q = !q, '(' if !q => n += 1, ')' if !q => { n -= 1; if n == 0 { break; } } '\n' => { line += 1; start = i as isize + 1; } _ => {} } i += 1; } if n > 0 { return Err((p, "a ) is missing in this text".into())); }
                        if !s.is_empty() { v.push(Piece::S(std::mem::take(&mut s))); } v.push(Piece::E(b[a..i].iter().collect(), l, k)); i += 1; }
                    x => s.push(x) } continue; }
                s.push(c); i += 1;
            }
            if three { // the first line break, and what all lines are moved in by, do not count
                if let Some(Piece::S(x)) = v.first_mut() { if x.starts_with('\n') { x.remove(0); } } else if s.starts_with('\n') { s.remove(0); }
                if v.is_empty() { let k = s.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0); s = s.lines().map(|l| l.get(k..).unwrap_or("")).collect::<Vec<_>>().join("\n"); }
            }
            if !s.is_empty() || v.is_empty() { v.push(Piece::S(s)); } o.push((Tok::Str(v), p)); continue;
        }
        let Some(op) = OPS.iter().find(|x| x.chars().enumerate().all(|(k, y)| b.get(i + k) == Some(&y))) else { return Err((p, format!("“{c}” has no meaning here"))) };
        match *op { "(" | "[" | "{" => deep.push(c), ")" | "]" | "}" => { deep.pop(); } _ => {} } i += op.len(); o.push((Tok::Op(op), p));
    }
    let p = Pos { line, col: (i as isize - start + 1).max(1) as u32 }; o.push((Tok::Line, p)); o.push((Tok::End, p)); Ok(o)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bin { Add, Sub, Mul, Div, Rem, Eq, Ne, Lt, Le, Gt, Ge }
#[derive(Clone, Debug)]
pub struct Ex { pub e: E, pub p: Pos }
#[derive(Clone, Debug)]
pub enum Part { S(String), E(Ex) }
#[derive(Clone, Debug)]
pub enum E {
    None, Bool(bool), Num(f64), Str(String), /// .red
    Word(String), Join(Vec<Part>), Color(u32), Id(String), List(Vec<Ex>), Map(Vec<(Ex, Ex)>), Range(Box<Ex>, Box<Ex>, bool), Not(Box<Ex>), Neg(Box<Ex>), Bin(Bin, Box<Ex>, Box<Ex>),
    And(Box<Ex>, Box<Ex>), Or(Box<Ex>, Box<Ex>), Coal(Box<Ex>, Box<Ex>), If(Box<Ex>, Vec<St>, Vec<St>), Match(Box<Ex>, Vec<(Vec<Ex>, Vec<St>)>, Vec<St>), Pick(Box<Ex>, Box<Ex>, Box<Ex>), Member(Box<Ex>, String, bool), Index(Box<Ex>, Box<Ex>),
    Call(Box<Ex>, Args), Fun(Rc<Fun>), Bind(Box<Ex>), Try(Box<Ex>),
}
#[derive(Clone, Debug, Default)]
pub struct Args { pub pos: Vec<Ex>, pub named: Vec<(String, Ex)>, pub block: Option<Rc<Fun>> }
#[derive(Clone, Debug, Default)]
pub struct Fun { pub name: String, pub params: Vec<(String, Option<Ex>)>, pub body: Vec<St>, pub p: Pos, /// written without names for what it gets: `it`
    pub it: bool }
#[derive(Clone, Debug)]
pub struct St { pub s: S, pub p: Pos }
#[derive(Clone, Debug)]
pub enum S {
    Let(Vec<String>, Ex), Set(Ex, Option<Bin>, Ex), SetNone(Ex, Ex), Ex(Ex), For(Vec<String>, Ex, Vec<St>), While(Ex, Vec<St>), Return(Option<Ex>), Break, Continue, Throw(Ex), Try(Vec<St>, String, Vec<St>), Spawn(Rc<Fun>), Fun(Rc<Fun>),
}
#[derive(Clone, Debug)]
pub enum Decl {
    Var { name: String, v: Option<Ex>, save: bool, p: Pos }, Fun(Rc<Fun>), Struct { name: String, fields: Vec<(String, Option<Ex>)>, funs: Vec<Rc<Fun>>, p: Pos },
    Window { name: String, args: Args, body: Rc<Fun>, p: Pos }, Menu { title: Ex, body: Rc<Fun>, p: Pos }, On { what: String, body: Rc<Fun>, p: Pos }, Every { t: Ex, body: Rc<Fun>, p: Pos }, Do(St),
}

pub struct Parser<'a> { file: &'a str, t: Vec<(Tok, Pos)>, i: usize, /// a { after a condition starts its block
    plain: bool }
type R<T> = Result<T, Fault>;
const WORDS: &[&str] = &["if", "else", "for", "in", "while", "return", "let", "var", "func", "break", "continue", "match", "try", "catch", "throw", "spawn", "not", "and", "or", "true", "false", "none"];

pub fn parse(file: &str, src: &str) -> R<(Option<String>, Vec<Decl>)> { let mut p = Parser::new(file, src, 1, 1)?; p.top() }
impl<'a> Parser<'a> {
    fn new(file: &'a str, src: &str, l: u32, c: u32) -> R<Parser<'a>> { Ok(Parser { file, t: lex(src, l, c).map_err(|(p, w)| Fault { file: file.into(), line: p.line, col: p.col, what: w })?, i: 0, plain: false }) }
    fn at(&self) -> &Tok { &self.t[self.i].0 }
    fn next(&self, n: usize) -> &Tok { &self.t[(self.i + n).min(self.t.len() - 1)].0 }
    fn p(&self) -> Pos { self.t[self.i].1 }
    fn go(&mut self) -> Tok { let t = self.t[self.i].0.clone(); if self.i + 1 < self.t.len() { self.i += 1; } t }
    fn bad<T>(&self, p: Pos, w: impl Into<String>) -> R<T> { Err(Fault { file: self.file.into(), line: p.line, col: p.col, what: w.into() }) }
    fn is(&self, o: &str) -> bool { matches!(self.at(), Tok::Op(x) if *x == o) }
    fn word(&self, w: &str) -> bool { matches!(self.at(), Tok::Id(x) if x == w) }
    fn eat(&mut self, o: &str) -> bool { let y = self.is(o); if y { self.go(); } y }
    fn eat_word(&mut self, w: &str) -> bool { let y = self.word(w); if y { self.go(); } y }
    fn show(&self) -> String { match self.at() { Tok::Num(n) => format!("{n}"), Tok::Str(_) => "a text".into(), Tok::Color(_) => "a colour".into(), Tok::Id(s) => format!("“{s}”"), Tok::Op(o) => format!("“{o}”"), Tok::Line => "the end of the line".into(), Tok::End => "the end of the file".into() } }
    fn need(&mut self, o: &str) -> R<()> { if self.eat(o) { Ok(()) } else { let s = self.show(); self.bad(self.p(), format!("“{o}” is expected here, not {s}")) } }
    fn name(&mut self) -> R<String> { let p = self.p(); match self.go() { Tok::Id(s) if !WORDS.contains(&s.as_str()) => Ok(s), Tok::Id(s) => self.bad(p, format!("“{s}” is a word of the language, not a name")), _ => { self.i -= 1; let s = self.show(); self.bad(p, format!("a name is expected here, not {s}")) } } }
    fn lines(&mut self) { while matches!(self.at(), Tok::Line) || self.is(";") { self.go(); } }
    fn end(&mut self) -> R<()> { if matches!(self.at(), Tok::Line | Tok::End) || self.is(";") { self.lines(); Ok(()) } else if self.is("}") { Ok(()) } else { let s = self.show(); self.bad(self.p(), format!("a new line is expected here, not {s}")) } }

    fn top(&mut self) -> R<(Option<String>, Vec<Decl>)> {
        let mut o = vec![]; let mut name = None; self.lines();
        while !matches!(self.at(), Tok::End) {
            if self.word("app") && matches!(self.next(1), Tok::Str(_)) { self.go(); if let Tok::Str(v) = self.go() { if let Some(Piece::S(s)) = v.first() { name = Some(s.clone()); } } if matches!(self.at(), Tok::Line) { self.lines(); continue; } self.need("{")?; self.lines(); while !self.eat("}") { if matches!(self.at(), Tok::End) { return self.bad(self.p(), "a } is missing at the end of the app"); } o.push(self.decl()?); self.end()?; } self.end()?; }
            else { o.push(self.decl()?); self.end()?; }
        }
        Ok((name, o))
    }
    fn decl(&mut self) -> R<Decl> {
        let p = self.p(); let w = if let Tok::Id(w) = self.at() { w.clone() } else { String::new() }; let named = matches!(self.next(1), Tok::Id(_));
        match w.as_str() {
            "state" | "save" | "let" | "var" if named => { self.go(); let name = self.name()?; let v = if self.eat("=") { self.lines_if_open(); Some(self.ex()?) } else { None }; Ok(Decl::Var { name, v, save: w == "save", p }) }
            "func" | "component" | "view" if named => { self.go(); let n = self.name()?; Ok(Decl::Fun(self.fun(n, p)?)) }
            "struct" if named => {
                self.go(); let name = self.name()?; self.need("{")?; self.lines(); let (mut fields, mut funs) = (vec![], vec![]);
                while !self.eat("}") { let p = self.p(); if self.eat_word("func") { let n = self.name()?; funs.push(self.fun(n, p)?); } else { if self.word("var") || self.word("let") { self.go(); } let n = self.name()?; let v = if self.eat("=") { Some(self.ex()?) } else { None }; fields.push((n, v)); if self.eat(",") { self.lines(); continue; } } self.end()?; }
                Ok(Decl::Struct { name, fields, funs, p })
            }
            "window" if named || matches!(self.next(1), Tok::Str(_)) => { self.go(); let name = if let Tok::Id(_) = self.at() { self.name()? } else { "main".into() }; let par = self.eat("("); let mut a = Args::default(); let was = std::mem::replace(&mut self.plain, true); while !self.is("{") && !self.is(")") && !matches!(self.at(), Tok::Line) { self.arg(&mut a)?; if !self.eat(",") { break; } self.lines(); } self.plain = was; if par { self.need(")")?; } let body = self.block("window", p)?; Ok(Decl::Window { name, args: a, body, p }) }
            "menu" if matches!(self.next(1), Tok::Str(_)) => { self.go(); let was = std::mem::replace(&mut self.plain, true); let title = self.ex()?; self.plain = was; Ok(Decl::Menu { title, body: self.block("menu", p)?, p }) }
            "on" if named => { self.go(); let what = match self.go() { Tok::Id(s) => s, _ => String::new() }; let mut ps = vec![]; if self.eat("(") { while !self.is(")") { ps.push((self.name()?, None)); if !self.eat(",") { break; } } self.need(")")?; } let b = self.stmts()?; Ok(Decl::On { body: Rc::new(Fun { name: format!("on {what}"), params: ps, body: b, p, it: false }), what, p }) }
            "every" => { self.go(); let was = std::mem::replace(&mut self.plain, true); let t = self.ex()?; self.plain = was; Ok(Decl::Every { t, body: self.block("every", p)?, p }) }
            _ => Ok(Decl::Do(self.st()?)),
        }
    }
    fn lines_if_open(&mut self) { while matches!(self.at(), Tok::Line) { self.go(); } }
    fn fun(&mut self, name: String, p: Pos) -> R<Rc<Fun>> {
        let mut params = vec![]; if self.eat("(") { while !self.is(")") { let n = self.name()?; let d = if self.eat("=") { Some(self.ex()?) } else { None }; params.push((n, d)); if !self.eat(",") { break; } } self.need(")")?; } let body = self.stmts()?; Ok(Rc::new(Fun { name, params, body, p, it: false }))
    }
    /// { a, b in … } or { … it … }
    fn block(&mut self, name: &str, p: Pos) -> R<Rc<Fun>> {
        let open = self.p(); self.need("{")?; let was = std::mem::replace(&mut self.plain, false); let mut params = vec![]; let mut k = 0; let mut heads = false;
        loop { match (self.next(k), self.next(k + 1)) { (Tok::Id(_), Tok::Op(",")) => k += 2, (Tok::Id(a), Tok::Id(b)) if b == "in" && a != "for" && !WORDS.contains(&a.as_str()) => { heads = true; break; } _ => break } }
        if heads { loop { params.push((self.name()?, None)); if !self.eat(",") { break; } } self.go(); }
        let it = !heads; if it { params.push(("it".into(), None)); } let body = self.until(open)?; self.plain = was; Ok(Rc::new(Fun { name: name.into(), params, body, p, it }))
    }
    fn until(&mut self, open: Pos) -> R<Vec<St>> { let mut o = vec![]; self.lines(); while !self.eat("}") { if matches!(self.at(), Tok::End) { return self.bad(open, "this { is never closed"); } o.push(self.st()?); self.end()?; } Ok(o) }
    fn stmts(&mut self) -> R<Vec<St>> { let p = self.p(); self.need("{")?; let was = std::mem::replace(&mut self.plain, false); let v = self.until(p)?; self.plain = was; Ok(v) }
    fn cond(&mut self) -> R<Ex> { let was = std::mem::replace(&mut self.plain, true); let e = self.ex()?; self.plain = was; Ok(e) }

    fn st(&mut self) -> R<St> {
        let p = self.p(); let ok = |s| Ok(St { s, p }); let w = if let Tok::Id(w) = self.at() { w.clone() } else { String::new() };
        match w.as_str() {
            "let" | "var" => { self.go(); let mut v = vec![]; let many = self.eat("("); loop { v.push(self.name()?); if !self.eat(",") { break; } } if many { self.need(")")?; } self.need("=")?; self.lines_if_open(); let e = self.ex()?; return ok(S::Let(v, e)); }
            "func" if matches!(self.next(1), Tok::Id(_)) => { self.go(); let n = self.name()?; return ok(S::Fun(self.fun(n, p)?)); }
            "for" => { self.go(); let mut v = vec![self.name()?]; if self.eat(",") { v.push(self.name()?); } if !self.eat_word("in") { let s = self.show(); return self.bad(self.p(), format!("“in” is expected here, not {s}")); } let e = self.cond()?; return ok(S::For(v, e, self.stmts()?)); }
            "while" => { self.go(); let e = self.cond()?; return ok(S::While(e, self.stmts()?)); }
            "return" => { self.go(); return ok(S::Return(if matches!(self.at(), Tok::Line | Tok::End) || self.is("}") || self.is(";") { None } else { Some(self.ex()?) })); }
            "break" => { self.go(); return ok(S::Break); } "continue" => { self.go(); return ok(S::Continue); } "throw" => { self.go(); return ok(S::Throw(self.ex()?)); }
            "try" if matches!(self.next(1), Tok::Op("{")) => { self.go(); let a = self.stmts()?; self.over_line("catch"); let mut n = String::new(); let mut b = vec![]; if self.eat_word("catch") { if let Tok::Id(_) = self.at() { n = self.name()?; } b = self.stmts()?; } return ok(S::Try(a, n, b)); }
            "spawn" if matches!(self.next(1), Tok::Op("{")) => { self.go(); return ok(S::Spawn(self.block("spawn", p)?)); }
            _ => {}
        }
        let e = self.ex()?;
        let op = match self.at() { Tok::Op("=") => Some(None), Tok::Op("+=") => Some(Some(Bin::Add)), Tok::Op("-=") => Some(Some(Bin::Sub)), Tok::Op("*=") => Some(Some(Bin::Mul)), Tok::Op("/=") => Some(Some(Bin::Div)), Tok::Op("%=") => Some(Some(Bin::Rem)), Tok::Op("??=") => { self.go(); let v = self.ex()?; return ok(S::SetNone(e, v)); } _ => None };
        if let Some(o) = op { if !matches!(e.e, E::Id(_) | E::Member(..) | E::Index(..)) { return self.bad(self.p(), "only a name, a field or a place in a list can be given a value"); } self.go(); self.lines_if_open(); let v = self.ex()?; return ok(S::Set(e, o, v)); }
        ok(S::Ex(e))
    }
    /// `else` and `catch` may stand on a line of their own
    fn over_line(&mut self, w: &str) { let k = self.i; while matches!(self.at(), Tok::Line) { self.go(); } if !self.word(w) { self.i = k; } }

    pub fn ex(&mut self) -> R<Ex> {
        let c = self.coal()?; if self.is("?") { self.go(); self.lines_if_open(); let a = self.ex()?; self.lines_if_open(); self.need(":")?; self.lines_if_open(); let b = self.ex()?; let p = c.p; return Ok(Ex { e: E::Pick(c.into(), a.into(), b.into()), p }); } Ok(c)
    }
    fn coal(&mut self) -> R<Ex> { let p = self.p(); let mut a = if self.word("try") { self.go(); let e = self.or()?; Ex { e: E::Try(e.into()), p } } else { self.or()? }; while self.is("??") { self.go(); self.lines_if_open(); let b = self.or()?; let p = a.p; a = Ex { e: E::Coal(a.into(), b.into()), p }; } Ok(a) }
    fn or(&mut self) -> R<Ex> { let mut a = self.and()?; while self.is("||") || self.word("or") { self.go(); self.lines_if_open(); let b = self.and()?; let p = a.p; a = Ex { e: E::Or(a.into(), b.into()), p }; } Ok(a) }
    fn and(&mut self) -> R<Ex> { let mut a = self.cmp()?; while self.is("&&") || self.word("and") { self.go(); self.lines_if_open(); let b = self.cmp()?; let p = a.p; a = Ex { e: E::And(a.into(), b.into()), p }; } Ok(a) }
    fn cmp(&mut self) -> R<Ex> {
        let mut a = self.range()?;
        loop { let o = match self.at() { Tok::Op("==") => Bin::Eq, Tok::Op("!=") => Bin::Ne, Tok::Op("<") => Bin::Lt, Tok::Op("<=") => Bin::Le, Tok::Op(">") => Bin::Gt, Tok::Op(">=") => Bin::Ge, Tok::Id(w) if w == "in" => { self.go(); let b = self.range()?; let p = a.p; a = Ex { e: E::Call(Ex { e: E::Member(b.into(), "has".into(), false), p }.into(), Args { pos: vec![a], ..Default::default() }), p }; continue; } _ => return Ok(a) }; self.go(); self.lines_if_open(); let b = self.range()?; let p = a.p; a = Ex { e: E::Bin(o, a.into(), b.into()), p }; }
    }
    fn range(&mut self) -> R<Ex> { let a = self.sum()?; if self.is("..") || self.is("..=") { let inc = self.is("..="); self.go(); let b = self.sum()?; let p = a.p; return Ok(Ex { e: E::Range(a.into(), b.into(), inc), p }); } Ok(a) }
    fn sum(&mut self) -> R<Ex> { let mut a = self.mul()?; loop { let o = match self.at() { Tok::Op("+") => Bin::Add, Tok::Op("-") => Bin::Sub, _ => return Ok(a) }; self.go(); self.lines_if_open(); let b = self.mul()?; let p = a.p; a = Ex { e: E::Bin(o, a.into(), b.into()), p }; } }
    fn mul(&mut self) -> R<Ex> { let mut a = self.un()?; loop { let o = match self.at() { Tok::Op("*") => Bin::Mul, Tok::Op("/") => Bin::Div, Tok::Op("%") => Bin::Rem, _ => return Ok(a) }; self.go(); self.lines_if_open(); let b = self.un()?; let p = a.p; a = Ex { e: E::Bin(o, a.into(), b.into()), p }; } }
    fn un(&mut self) -> R<Ex> {
        let p = self.p(); if self.eat("!") || self.eat_word("not") { let e = self.un()?; return Ok(Ex { e: E::Not(e.into()), p }); } if self.eat("-") { let e = self.un()?; return Ok(Ex { e: if let E::Num(n) = e.e { E::Num(-n) } else { E::Neg(e.into()) }, p }); }
        if self.eat("$") { let e = self.post()?; if !matches!(e.e, E::Id(_) | E::Member(..) | E::Index(..)) { return self.bad(p, "$ stands before the name of a state"); } return Ok(Ex { e: E::Bind(e.into()), p }); } if self.word("try") { self.go(); let e = self.un()?; return Ok(Ex { e: E::Try(e.into()), p }); } self.post()
    }
    fn arg(&mut self, a: &mut Args) -> R<()> { if let (Tok::Id(n), Tok::Op(":")) = (self.at().clone(), self.next(1)) { self.go(); self.go(); self.lines_if_open(); let v = self.ex()?; a.named.push((n, v)); } else { if !a.named.is_empty() { return self.bad(self.p(), "what has no name comes before what has one"); } let v = self.ex()?; a.pos.push(v); } Ok(()) }
    fn args(&mut self) -> R<Args> { let was = std::mem::replace(&mut self.plain, false); let mut a = Args::default(); self.need("(")?; while !self.is(")") { self.arg(&mut a)?; if !self.eat(",") { break; } } self.need(")")?; self.plain = was; Ok(a) }
    fn post(&mut self) -> R<Ex> {
        let mut e = self.atom()?;
        loop {
            // .something on the next line goes on with this one
            if matches!(self.at(), Tok::Line) { let mut k = 0; while matches!(self.next(k), Tok::Line) { k += 1; } if matches!(self.next(k), Tok::Op("." | "?.")) && matches!(self.next(k + 1), Tok::Id(_)) { self.i += k; } else { return Ok(e); } }
            let p = self.p();
            if self.is(".") || self.is("?.") { let opt = self.is("?."); self.go(); let n = match self.go() { Tok::Id(s) => s, Tok::Num(n) => format!("{n}"), _ => { self.i -= 1; let s = self.show(); return self.bad(self.p(), format!("a name is expected after the point, not {s}")); } }; e = Ex { e: E::Member(e.into(), n, opt), p }; }
            else if self.is("(") { let mut a = self.args()?; if self.is("{") && !self.plain { a.block = Some(self.block("block", p)?); } let at = e.p; e = Ex { e: E::Call(e.into(), a), p: at }; if matches!(&e.e, E::Call(c, _) if matches!(c.e, E::Member(..))) { if let E::Call(c, _) = &e.e { e.p = c.p; } } }
            else if self.is("[") { let was = std::mem::replace(&mut self.plain, false); self.go(); let i = self.ex()?; self.need("]")?; self.plain = was; e = Ex { e: E::Index(e.into(), i.into()), p }; }
            else if self.is("{") && !self.plain && matches!(e.e, E::Id(_) | E::Member(..)) { let b = self.block("block", p)?; let q = e.p; e = Ex { e: E::Call(e.into(), Args { block: Some(b), ..Default::default() }), p: q }; }
            else { return Ok(e); }
        }
    }
    fn atom(&mut self) -> R<Ex> {
        let p = self.p(); let ok = |e| Ok(Ex { e, p });
        match self.go() {
            Tok::Num(n) => ok(E::Num(n)), Tok::Color(c) => ok(E::Color(c)),
            Tok::Str(v) => { if let [Piece::S(s)] = &v[..] { return ok(E::Str(s.clone())); } let mut o = vec![]; for x in v { o.push(match x { Piece::S(s) => Part::S(s), Piece::E(s, l, c) => { let mut q = Parser::new(self.file, &s, l, c)?; let e = q.ex()?; if !matches!(q.at(), Tok::Line | Tok::End) { let s = q.show(); return self.bad(q.p(), format!("a ) is expected here, not {s}")); } Part::E(e) } }); } ok(E::Join(o)) }
            Tok::Id(w) => match w.as_str() {
                "true" => ok(E::Bool(true)), "false" => ok(E::Bool(false)), "none" => ok(E::None),
                "if" => { let c = self.cond()?; let a = self.stmts()?; self.over_line("else"); let b = if self.eat_word("else") { if self.word("if") { let q = self.p(); let e = self.atom()?; vec![St { s: S::Ex(e), p: q }] } else { self.stmts()? } } else { vec![] }; ok(E::If(c.into(), a, b)) }
                "match" => { let c = self.cond()?; self.need("{")?; self.lines(); let (mut arms, mut els) = (vec![], vec![]); let was = std::mem::replace(&mut self.plain, true); while !self.eat("}") { if self.eat_word("else") { self.eat("=>"); els = self.arm()?; } else { let mut v = vec![self.ex()?]; while self.eat(",") { self.lines_if_open(); v.push(self.ex()?); } self.eat("=>"); arms.push((v, self.arm()?)); } self.eat(","); if self.i > 0 && matches!(self.t[self.i - 1].0, Tok::Op("}")) { self.lines(); } else { self.end()?; } } self.plain = was; ok(E::Match(c.into(), arms, els)) }
                "func" => ok(E::Fun(self.fun("func".into(), p)?)),
                w if WORDS.contains(&w) => self.bad(p, format!("“{w}” cannot stand here")), _ => ok(E::Id(w)),
            },
            Tok::Op("(") => { let was = std::mem::replace(&mut self.plain, false); let e = self.ex()?; self.need(")")?; self.plain = was; Ok(e) }
            Tok::Op("[") => {
                let was = std::mem::replace(&mut self.plain, false); if self.eat(":") { self.need("]")?; self.plain = was; return ok(E::Map(vec![])); } let (mut l, mut m) = (vec![], vec![]);
                while !self.is("]") { if let (Tok::Id(n), Tok::Op(":")) = (self.at().clone(), self.next(1)) { let q = self.p(); self.go(); self.go(); m.push((Ex { e: E::Str(n), p: q }, self.ex()?)); } else { let k = self.ex()?; if self.eat(":") { m.push((k, self.ex()?)); } else { l.push(k); } } if !self.eat(",") { break; } }
                self.need("]")?; self.plain = was; if !l.is_empty() && !m.is_empty() { return self.bad(p, "a list or a table, not both"); } ok(if m.is_empty() { E::List(l) } else { E::Map(m) })
            }
            Tok::Op("{") => { self.i -= 1; let b = self.block("block", p)?; ok(E::Fun(b)) }
            // .red, .center: a word that means something to what gets it
            Tok::Op(".") => match self.go() { Tok::Id(s) => ok(E::Word(s)), _ => { self.i -= 1; self.bad(p, "a name is expected after the point") } },
            _ => { self.i -= 1; let s = self.show(); self.bad(p, format!("a value is expected here, not {s}")) }
        }
    }
    fn arm(&mut self) -> R<Vec<St>> { if self.is("{") { self.stmts() } else { let was = std::mem::replace(&mut self.plain, false); let s = self.st()?; self.plain = was; Ok(vec![s]) } }
}
