//! From the tree to code for the machine in `vm`. Names that nobody knows are
//! found here, before the app runs.
use crate::parse::{Args, Bin, Decl, Ex, Fault, Fun, Part, Pos, St, E, S};
use crate::vm::{Lib, V};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug)]
pub enum Op {
    K(u32), /// a text of the app, in the language of the user
    T(u32), None, True, False, Pop, Dup, Dup2, /// the value of a line: something to show, or what the block gives back
    Emit, Get(u16), Set(u16), New(u16), GetC(u16), SetC(u16), NewC(u16), Up(u16), SetUp(u16), Glob(u16), SetGlob(u16), Member(u32), SetMember(u32), Index, SetIndex, Call(u32), Jump(u32), JumpNot(u32), AndJump(u32), OrJump(u32), SomeJump(u32), NoneJump(u32), Bin(Bin), Not, Neg,
    List(u16), Map(u16), Range(bool), Join(u16, u32), Clo(u32), Ret, End, Iter(u16), Next(u16, u16, u16, u32), Throw, TryIn(u32), TryOut, Spawn, BindG(u16), BindL(u16), BindUp(u16), BindM(u32), BindI, Obj(u16, u16), Missing(u16, u32), /// what was kept from last time stands above what the app starts with
    Same(u16),
}
pub struct Proto { pub name: String, pub file: Rc<str>, pub code: Vec<Op>, pub at: Vec<Pos>, pub params: Vec<Rc<str>>, pub needs: usize, pub slots: usize, pub boxed: Vec<u16>, pub ups: Vec<(bool, u16)>, pub free: bool }
#[derive(Debug)]
pub struct Site { pub n: usize, pub names: Vec<Rc<str>>, pub block: bool, pub method: Option<Rc<str>> }
pub struct Type { pub name: Rc<str>, pub fields: Vec<Rc<str>>, pub funs: std::cell::RefCell<HashMap<Rc<str>, V>> }

#[derive(Default)]
pub struct Code { pub consts: Vec<V>, pub words: Vec<Rc<str>>, pub sites: Vec<Site>, pub protos: Vec<Rc<Proto>>, pub types: Vec<Rc<Type>>, pub globals: Vec<String>, pub saves: Vec<u16>, seen: HashMap<Rc<str>, u32>, strs: HashMap<Rc<str>, u32> }
pub struct Win { pub name: String, pub args: u32, pub body: u32 }
#[derive(Default)]
pub struct Program { pub name: String, pub start: Vec<u32>, pub wins: Vec<Win>, pub menus: Vec<(u32, u32)>, pub on: HashMap<String, u32>, pub every: Vec<(u32, u32)>, /// names of globals that the app declares
    pub names: HashMap<String, u16> }

impl Code {
    pub fn word(&mut self, s: &str) -> u32 { if let Some(i) = self.seen.get(s) { return *i; } let r: Rc<str> = s.into(); self.words.push(r.clone()); self.seen.insert(r, self.words.len() as u32 - 1); self.words.len() as u32 - 1 }
    fn text(&mut self, s: &str) -> u32 { if let Some(i) = self.strs.get(s) { return *i; } let r: Rc<str> = s.into(); self.consts.push(V::Str(r.clone())); self.strs.insert(r, self.consts.len() as u32 - 1); self.consts.len() as u32 - 1 }
}

struct Local { name: String, slot: u16, deep: u32 }
#[derive(Default)]
struct Fs { locals: Vec<Local>, deep: u32, slots: u16, caught: Vec<bool>, ups: Vec<(String, bool, u16)>, code: Vec<Op>, at: Vec<Pos>, loops: Vec<(usize, Vec<usize>, usize)>, tries: usize }
pub struct Comp<'a> { pub code: &'a mut Code, pub lib: &'a Lib, pub names: HashMap<String, u16>, file: Rc<str>, fs: Vec<Fs>, p: Pos }
type R<T> = Result<T, Fault>;
const NO: u16 = u16::MAX;

/// All files of an app together: they know each other's names.
pub fn compile(code: &mut Code, lib: &Lib, files: &[(String, String)]) -> Result<Program, Vec<Fault>> {
    let mut trees = vec![]; let mut bad = vec![]; let mut name = String::new();
    for (f, s) in files { match crate::parse::parse(f, s) { Ok((n, d)) => { if let Some(n) = n { name = n; } trees.push((f, d)); } Err(e) => bad.push(e) } }
    if !bad.is_empty() { return Err(bad); }
    let mut c = Comp { code, lib, names: HashMap::new(), file: "".into(), fs: vec![], p: Pos::default() };
    for (f, d) in &trees { for d in d { let (n, p) = match d { Decl::Var { name, p, .. } | Decl::Struct { name, p, .. } => (name, *p), Decl::Fun(f) => (&f.name, f.p), _ => continue }; if c.names.contains_key(n) { bad.push(Fault { file: f.to_string(), line: p.line, col: p.col, what: format!("“{n}” exists already") }); continue; } let i = c.code.globals.len() as u16; c.code.globals.push(n.clone()); c.names.insert(n.clone(), i); } }
    let mut o = Program { name, ..Default::default() };
    // functions and kinds first, then what happens in order
    for pass in 0..2 { for (f, d) in &trees { c.file = f.as_str().into(); for d in d { if (pass == 0) == matches!(d, Decl::Fun(_) | Decl::Struct { .. }) { c.fs.clear(); if let Err(e) = c.decl(d, &mut o) { bad.push(e); } } } } }
    if !bad.is_empty() { bad.sort_by_key(|b| (b.file.clone(), b.line)); return Err(bad); } o.names = c.names.clone(); Ok(o)
}

impl Comp<'_> {
    fn bad<T>(&self, p: Pos, w: impl Into<String>) -> R<T> { Err(Fault { file: self.file.to_string(), line: p.line, col: p.col, what: w.into() }) }
    fn f(&mut self) -> &mut Fs { self.fs.last_mut().unwrap() }
    fn op(&mut self, o: Op) -> usize { let p = self.p; let f = self.f(); f.code.push(o); f.at.push(p); f.code.len() - 1 }
    fn here(&mut self) -> u32 { self.f().code.len() as u32 }
    fn fix(&mut self, i: usize) { let h = self.here(); let o = &mut self.f().code[i]; match o { Op::Jump(x) | Op::JumpNot(x) | Op::AndJump(x) | Op::OrJump(x) | Op::SomeJump(x) | Op::NoneJump(x) | Op::Next(_, _, _, x) | Op::TryIn(x) | Op::Missing(_, x) => *x = h, _ => {} } }
    fn local(&mut self, n: &str) -> u16 { let f = self.f(); let s = f.slots; f.slots += 1; f.caught.push(false); let deep = f.deep; f.locals.push(Local { name: n.into(), slot: s, deep }); s }
    fn enter(&mut self) { self.f().deep += 1; }
    fn leave(&mut self) { let f = self.f(); f.deep -= 1; let d = f.deep; f.locals.retain(|l| l.deep <= d); }

    fn start(&mut self, st: &St) -> R<u32> { let f = Fun { name: "start".into(), body: vec![st.clone()], p: st.p, ..Default::default() }; self.proto(&f, &[]) }
    fn decl(&mut self, d: &Decl, o: &mut Program) -> R<()> {
        match d {
            Decl::Var { name, v, save, p } => { let i = self.names[name]; if *save { self.code.saves.push(i); } if let Some(v) = v { let f = self.with(*p, |c| { c.ex(v)?; c.op(if *save { Op::Same(i) } else { Op::SetGlob(i) }); if *save { c.op(Op::SetGlob(i)); } Ok(()) })?; if *save { /* the kept value, if there is one, wins: see `Vm::start` */ } o.start.push(f); } }
            Decl::Fun(f) => { let i = self.names[&f.name]; let k = self.proto(f, &[])?; let g = self.with(f.p, |c| { c.op(Op::Clo(k)); c.op(Op::SetGlob(i)); Ok(()) })?; o.start.push(g); }
            Decl::Struct { name, fields, funs, p } => {
                let t = self.code.types.len() as u16; self.code.types.push(Rc::new(Type { name: name.as_str().into(), fields: fields.iter().map(|f| f.0.as_str().into()).collect(), funs: Default::default() })); let i = self.names[name];
                // Note(title: "x") is a call of a function that makes one
                let mk = Fun { name: name.clone(), params: fields.iter().map(|(n, v)| (n.clone(), Some(v.clone().unwrap_or(Ex { e: E::None, p: *p })))).collect(), p: *p, ..Default::default() };
                self.begin(&mk)?; let n = fields.len() as u16; for k in 0..n { self.op(Op::Get(k)); } self.op(Op::Obj(t, n)); self.op(Op::Ret); let k = self.finish(&mk); let k = self.with(*p, |c| { c.op(Op::Clo(k)); c.op(Op::SetGlob(i)); Ok(()) })?; o.start.push(k);
                for f in funs { let mut g = (**f).clone(); g.params.insert(0, ("self".into(), None)); let k = self.proto(&g, &[])?; self.code.types[t as usize].funs.borrow_mut().insert(f.name.as_str().into(), V::Num(k as f64)); }
            }
            Decl::Window { name, args, body, p } => { let a = self.table(args, &body.params, *p)?; let b = self.proto(body, &[])?; o.wins.push(Win { name: name.clone(), args: a, body: b }); }
            Decl::Menu { title, body, p } => { let t = self.with(*p, |c| { c.arg(title)?; c.op(Op::Ret); Ok(()) })?; let b = self.proto(body, &[])?; o.menus.push((t, b)); }
            Decl::On { what, body, p } => { if !["start", "open", "quit", "active", "reopen", "news"].contains(&what.as_str()) { return self.bad(*p, format!("“on {what}” does not exist: there are start, open, reopen, active, news and quit")); } let b = self.proto(body, &[])?; o.on.insert(what.clone(), b); }
            Decl::Every { t, body, p } => { let t = self.with(*p, |c| { c.ex(t)?; c.op(Op::Ret); Ok(()) })?; let b = self.proto(body, &[])?; o.every.push((t, b)); }
            Decl::Do(s) => { let k = self.start(s)?; o.start.push(k); }
        } Ok(())
    }
    /// The words of a window (`title: …, width: …`) as a function that gives a table.
    fn table(&mut self, a: &Args, params: &[(String, Option<Ex>)], p: Pos) -> R<u32> { let f = Fun { p, params: params.iter().filter(|x| x.0 != "it").cloned().collect(), ..Default::default() }; self.begin(&f)?; let c = &mut *self; {  let mut n = 0; if let Some(t) = a.pos.first() { let k = c.code.text("title"); c.op(Op::K(k)); c.arg(t)?; n += 1; } for (k, v) in &a.named { let k = c.code.text(k); c.op(Op::K(k)); c.arg(v)?; n += 1; } c.op(Op::Map(n)); c.op(Op::Ret); } Ok(self.finish(&f)) }
    fn with(&mut self, p: Pos, g: impl FnOnce(&mut Self) -> R<()>) -> R<u32> { let f = Fun { p, ..Default::default() }; self.begin(&f)?; g(self)?; self.op(Op::End); Ok(self.finish(&f)) }
    fn begin(&mut self, f: &Fun) -> R<()> {
        self.fs.push(Fs::default()); self.p = f.p; for (n, _) in &f.params { self.local(n); }
        for (i, (_, d)) in f.params.iter().enumerate() { if let Some(d) = d { let j = self.op(Op::Missing(i as u16, 0)); self.ex(d)?; self.op(Op::Set(i as u16)); self.fix(j); } } Ok(())
    }
    fn finish(&mut self, f: &Fun) -> u32 {
        let mut s = self.fs.pop().unwrap(); let caught = s.caught;
        for o in &mut s.code { *o = match *o { Op::Get(i) if caught[i as usize] => Op::GetC(i), Op::Set(i) if caught[i as usize] => Op::SetC(i), Op::New(i) if caught[i as usize] => Op::NewC(i), o => o }; }
        let n = f.params.len(); let boxed = (0..n as u16).filter(|i| caught[*i as usize]).collect(); let needs = f.params.iter().take_while(|p| p.1.is_none()).count();
        self.code.protos.push(Rc::new(Proto { name: f.name.clone(), file: self.file.clone(), code: s.code, at: s.at, params: f.params.iter().map(|p| p.0.as_str().into()).collect(), needs: if f.it { 0 } else { needs }, slots: s.slots as usize, boxed, ups: s.ups.iter().map(|u| (u.1, u.2)).collect(), free: f.it || matches!(f.name.as_str(), "block" | "func" | "window" | "spawn" | "every" | "menu") })); self.code.protos.len() as u32 - 1
    }
    fn proto(&mut self, f: &Fun, _x: &[()]) -> R<u32> { let p = self.p; self.begin(f)?; let r = self.block(&f.body); if let Err(e) = r { self.fs.pop(); return Err(e); } self.op(Op::End); let k = self.finish(f); self.p = p; Ok(k) }

    fn block(&mut self, b: &[St]) -> R<()> { self.enter(); for s in b { self.st(s)?; } self.leave(); Ok(()) }
    fn st(&mut self, s: &St) -> R<()> {
        self.p = s.p;
        match &s.s {
            S::Ex(Ex { e: E::If(c, a, b), .. }) => { self.ex(c)?; let j = self.op(Op::JumpNot(0)); self.block(a)?; if b.is_empty() { self.fix(j); } else { let k = self.op(Op::Jump(0)); self.fix(j); self.block(b)?; self.fix(k); } }
            S::Ex(Ex { e: E::Match(c, arms, els), .. }) => self.arms(c, arms, els, false)?,
            S::Ex(e) => { self.ex(e)?; self.op(Op::Emit); }
            S::Let(n, e) => { self.ex(e)?; if let [n] = &n[..] { let i = self.local(n); self.op(Op::New(i)); } else { for (k, n) in n.iter().enumerate() { self.op(Op::Dup); self.code.consts.push(V::Num(k as f64)); let c = self.code.consts.len() as u32 - 1; self.op(Op::K(c)); self.op(Op::Index); let i = self.local(n); self.op(Op::New(i)); } self.op(Op::Pop); } }
            S::Set(t, o, v) => match &t.e {
                E::Id(n) => { if o.is_some() { self.id(n, t.p)?; } self.ex(v)?; if let Some(o) = o { self.op(Op::Bin(*o)); } self.store(n, t.p)?; }
                E::Member(a, n, _) => { self.ex(a)?; let n = self.code.word(n); if let Some(o) = o { self.op(Op::Dup); self.op(Op::Member(n)); self.ex(v)?; self.op(Op::Bin(*o)); } else { self.ex(v)?; } self.p = t.p; self.op(Op::SetMember(n)); }
                E::Index(a, i) => { self.ex(a)?; self.ex(i)?; if let Some(o) = o { self.op(Op::Dup2); self.op(Op::Index); self.ex(v)?; self.op(Op::Bin(*o)); } else { self.ex(v)?; } self.p = t.p; self.op(Op::SetIndex); } _ => {}
            },
            S::SetNone(t, v) => { self.ex(t)?; let j = self.op(Op::SomeJump(0)); let s = St { s: S::Set(t.clone(), None, v.clone()), p: s.p }; self.st(&s)?; let k = self.op(Op::Jump(0)); self.fix(j); self.op(Op::Pop); self.fix(k); }
            S::For(n, e, b) => {
                self.ex(e)?; self.enter(); let it = self.local("·"); self.op(Op::Iter(it)); let a = self.local(&n[0]); let c = if n.len() > 1 { self.local(&n[1]) } else { NO }; let top = self.here(); let (a, c) = if c == NO { (NO, a) } else { (a, c) }; let j = self.op(Op::Next(it, a, c, 0));
                let (h, d) = (top as usize, self.f().tries); self.f().loops.push((h, vec![], d)); self.fresh(a); self.fresh(c); self.block(b)?; self.op(Op::Jump(top)); self.fix(j); let l = self.f().loops.pop().unwrap(); for i in l.1 { self.fix(i); } self.leave();
            }
            S::While(c, b) => { let top = self.here(); self.ex(c)?; let j = self.op(Op::JumpNot(0)); let d = self.f().tries; self.f().loops.push((top as usize, vec![], d)); self.block(b)?; self.op(Op::Jump(top)); self.fix(j); let l = self.f().loops.pop().unwrap(); for i in l.1 { self.fix(i); } }
            S::Break | S::Continue => { let Some((top, _, d)) = self.f().loops.last().map(|l| (l.0, 0, l.2)) else { return self.bad(s.p, "this is not in a loop") }; let t = self.f().tries; for _ in d..t { self.op(Op::TryOut); } if matches!(s.s, S::Continue) { self.op(Op::Jump(top as u32)); } else { let j = self.op(Op::Jump(0)); self.f().loops.last_mut().unwrap().1.push(j); } }
            S::Return(e) => { match e { Some(e) => self.ex(e)?, None => { self.op(Op::None); } } self.op(Op::Ret); }
            S::Throw(e) => { self.ex(e)?; self.op(Op::Throw); }
            S::Try(a, n, b) => { let j = self.op(Op::TryIn(0)); self.f().tries += 1; self.block(a)?; self.f().tries -= 1; self.op(Op::TryOut); let k = self.op(Op::Jump(0)); self.fix(j); self.enter(); let i = self.local(if n.is_empty() { "·" } else { n }); self.op(Op::New(i)); self.block(b)?; self.leave(); self.fix(k); }
            S::Spawn(f) => { let k = self.proto(f, &[])?; self.op(Op::Clo(k)); self.op(Op::Spawn); }
            S::Fun(f) => { let i = self.local(&f.name); self.op(Op::None); self.op(Op::New(i)); let k = self.proto(f, &[])?; self.op(Op::Clo(k)); self.op(Op::Set(i)); }
        } Ok(())
    }
    /// A name of a loop is a new one in each round, so that what happens later sees its own.
    fn fresh(&mut self, _i: u16) {}
    fn arms(&mut self, c: &Ex, arms: &[(Vec<Ex>, Vec<St>)], els: &[St], val: bool) -> R<()> {
        self.ex(c)?; self.enter(); let t = self.local("·"); self.op(Op::New(t)); let mut outs = vec![];
        for (v, b) in arms { let mut hits = vec![]; for x in v { self.op(Op::Get(t)); if let E::Range(a, z, inc) = &x.e { self.ex(a)?; self.ex(z)?; self.op(Op::Range(*inc)); let w: Rc<str> = "within".into(); self.code.sites.push(Site { n: 1, names: vec![], block: false, method: Some(w) }); let k = self.code.sites.len() as u32 - 1; self.op(Op::Call(k)); } else { self.ex(x)?; self.op(Op::Bin(Bin::Eq)); } let j = self.op(Op::JumpNot(0)); hits.push(self.op(Op::Jump(0))); self.fix(j); }
            let skip = self.op(Op::Jump(0)); for h in hits { self.fix(h); } if val { self.val(b)?; } else { self.block(b)?; } outs.push(self.op(Op::Jump(0))); self.fix(skip); }
        if val { self.val(els)?; } else { self.block(els)?; } for o in outs { self.fix(o); } self.leave(); Ok(())
    }
    /// A block whose last line is its value.
    fn val(&mut self, b: &[St]) -> R<()> { self.enter(); let Some((l, r)) = b.split_last() else { self.op(Op::None); self.leave(); return Ok(()) }; for s in r { self.st(s)?; } if let S::Ex(e) = &l.s { self.p = l.p; self.ex(e)?; } else { self.st(l)?; self.op(Op::None); } self.leave(); Ok(()) }

    /// Where a name lives: here, further out, in the app, in the library.
    fn find(&mut self, k: usize, n: &str) -> Option<(bool, u16)> {
        if let Some(l) = self.fs[k].locals.iter().rev().find(|l| l.name == n) { return Some((true, l.slot)); } if let Some(i) = self.fs[k].ups.iter().position(|u| u.0 == n) { return Some((false, i as u16)); } if k == 0 { return None; }
        let (here, i) = self.find(k - 1, n)?; if here { self.fs[k - 1].caught[i as usize] = true; } self.fs[k].ups.push((n.into(), here, i)); Some((false, self.fs[k].ups.len() as u16 - 1))
    }
    fn id(&mut self, n: &str, p: Pos) -> R<()> {
        self.p = p; let k = self.fs.len() - 1; match self.find(k, n) { Some((true, i)) => { self.op(Op::Get(i)); } Some((false, i)) => { self.op(Op::Up(i)); } None => { if let Some(i) = self.names.get(n) { let i = *i; self.op(Op::Glob(i)); } else if let Some(v) = self.lib.get(n) { self.code.consts.push(v); let c = self.code.consts.len() as u32 - 1; self.op(Op::K(c)); } else { return self.bad(p, format!("nobody knows “{n}”{}", self.near(n))); } } } Ok(())
    }
    fn near(&self, n: &str) -> String { let far = |a: &str, b: &str| { let b: Vec<char> = b.chars().collect(); let mut r: Vec<usize> = (0..=b.len()).collect(); for (i, c) in a.chars().enumerate() { let mut l = r[0]; r[0] = i + 1; for j in 0..b.len() { let t = r[j + 1]; r[j + 1] = (l + (c.to_ascii_lowercase() != b[j].to_ascii_lowercase()) as usize).min(r[j] + 1).min(t + 1); l = t; } } r[b.len()] }; let mut v: Vec<(usize, String)> = self.names.keys().map(|k| k.as_str()).chain(self.lib.names()).chain(self.fs.iter().flat_map(|f| f.locals.iter().map(|l| l.name.as_str()))).map(|k| (far(n, k), k.to_string())).collect(); v.sort(); match v.first() { Some((d, k)) if *d <= (n.len() / 3).max(1) => format!(": did you mean “{k}”?"), _ => String::new() } }
    fn store(&mut self, n: &str, p: Pos) -> R<()> { self.p = p; let k = self.fs.len() - 1; match self.find(k, n) { Some((true, i)) => { self.op(Op::Set(i)); } Some((false, i)) => { self.op(Op::SetUp(i)); } None => { if let Some(i) = self.names.get(n) { let i = *i; self.op(Op::SetGlob(i)); } else { return self.bad(p, format!("nobody knows “{n}”: a new name begins with “let”{}", self.near(n))); } } } Ok(()) }
    fn arg(&mut self, e: &Ex) -> R<()> { match &e.e { E::Str(s) => { self.p = e.p; let k = self.code.text(s); self.op(Op::T(k)); Ok(()) } E::Pick(c, a, b) => { self.ex(c)?; let j = self.op(Op::JumpNot(0)); self.arg(a)?; let k = self.op(Op::Jump(0)); self.fix(j); self.arg(b)?; self.fix(k); Ok(()) } E::List(v) if !v.is_empty() && v.iter().all(|x| matches!(x.e, E::Str(_))) => { for x in v { self.arg(x)?; } self.op(Op::List(v.len() as u16)); Ok(()) } _ => self.ex(e) } }
    fn call(&mut self, a: &Args, method: Option<&str>, p: Pos) -> R<()> {
        // What goes to a function of this app may be shown, so it is looked up in the language of the person. What goes to the
        // system or to a value is a word of the program: `board.ask("now")`, `e.has("wrong")`; but `title:` or `sub:` is read.
        let plain = method.is_some_and(|m| m != "tip"); for x in &a.pos { if plain { self.ex(x)?; } else { self.arg(x)?; } } for (n, x) in &a.named { if matches!(n.as_str(), "key" | "symbol" | "to" | "id" | "kind" | "style" | "kinds") { self.ex(x)?; } else { self.arg(x)?; } }
        if let Some(b) = &a.block { let k = self.proto(b, &[])?; self.op(Op::Clo(k)); }
        self.p = p; self.code.sites.push(Site { n: a.pos.len(), names: a.named.iter().map(|x| x.0.as_str().into()).collect(), block: a.block.is_some(), method: method.map(Into::into) }); let k = self.code.sites.len() as u32 - 1; self.op(Op::Call(k)); Ok(())
    }
    fn ex(&mut self, e: &Ex) -> R<()> {
        self.p = e.p;
        match &e.e {
            E::None => { self.op(Op::None); } E::Bool(b) => { self.op(if *b { Op::True } else { Op::False }); } E::Num(n) => { self.code.consts.push(V::Num(*n)); let c = self.code.consts.len() as u32 - 1; self.op(Op::K(c)); } E::Color(c) => { self.code.consts.push(V::Color(*c)); let c = self.code.consts.len() as u32 - 1; self.op(Op::K(c)); }
            E::Str(s) | E::Word(s) => { let k = self.code.text(s); self.op(Op::K(k)); }
            E::Join(v) => { let mut t = String::new(); let mut n = 0; for x in v { match x { Part::S(s) => t.push_str(s), Part::E(e) => { t.push_str("{}"); self.ex(e)?; n += 1; } } } self.p = e.p; let k = self.code.text(&t); self.op(Op::Join(n, k)); }
            E::Id(n) => self.id(n, e.p)?, E::List(v) => { for x in v { self.ex(x)?; } self.op(Op::List(v.len() as u16)); } E::Map(v) => { for (k, x) in v { self.ex(k)?; self.ex(x)?; } self.op(Op::Map(v.len() as u16)); }
            E::Range(a, b, i) => { self.ex(a)?; self.ex(b)?; self.op(Op::Range(*i)); } E::Not(a) => { self.ex(a)?; self.op(Op::Not); } E::Neg(a) => { self.ex(a)?; self.p = e.p; self.op(Op::Neg); }
            E::Bin(o, a, b) => { self.ex(a)?; self.ex(b)?; self.p = e.p; self.op(Op::Bin(*o)); }
            E::And(a, b) => { self.ex(a)?; let j = self.op(Op::AndJump(0)); self.ex(b)?; self.fix(j); } E::Or(a, b) => { self.ex(a)?; let j = self.op(Op::OrJump(0)); self.ex(b)?; self.fix(j); } E::Coal(a, b) => { self.ex(a)?; let j = self.op(Op::SomeJump(0)); self.ex(b)?; self.fix(j); }
            E::Pick(c, a, b) => { self.ex(c)?; let j = self.op(Op::JumpNot(0)); self.ex(a)?; let k = self.op(Op::Jump(0)); self.fix(j); self.ex(b)?; self.fix(k); }
            E::If(c, a, b) => { self.ex(c)?; let j = self.op(Op::JumpNot(0)); self.val(a)?; let k = self.op(Op::Jump(0)); self.fix(j); self.val(b)?; self.fix(k); } E::Match(c, arms, els) => self.arms(c, arms, els, true)?,
            E::Member(a, n, opt) => { self.ex(a)?; let j = opt.then(|| self.op(Op::NoneJump(0))); self.p = e.p; let n = self.code.word(n); self.op(Op::Member(n)); if let Some(j) = j { self.fix(j); } }
            E::Index(a, i) => { self.ex(a)?; self.ex(i)?; self.p = e.p; self.op(Op::Index); }
            E::Call(f, a) => match &f.e { E::Member(o, n, opt) => { self.ex(o)?; let j = opt.then(|| self.op(Op::NoneJump(0))); self.call(a, Some(n), f.p)?; if let Some(j) = j { self.fix(j); } } _ => { self.ex(f)?; self.call(a, None, f.p)?; } },
            E::Fun(f) => { let k = self.proto(f, &[])?; self.op(Op::Clo(k)); }
            E::Try(a) => { let j = self.op(Op::TryIn(0)); self.f().tries += 1; self.ex(a)?; self.f().tries -= 1; self.op(Op::TryOut); let k = self.op(Op::Jump(0)); self.fix(j); self.op(Op::Pop); self.op(Op::None); self.fix(k); }
            E::Bind(a) => match &a.e {
                E::Id(n) => { let k = self.fs.len() - 1; match self.find(k, n) { Some((true, i)) => { self.f().caught[i as usize] = true; self.op(Op::BindL(i)); } Some((false, i)) => { self.op(Op::BindUp(i)); } None => { let Some(i) = self.names.get(n).copied() else { return self.bad(a.p, format!("nobody knows “{n}”{}", self.near(n))) }; self.op(Op::BindG(i)); } } }
                E::Member(o, n, _) => { self.ex(o)?; let n = self.code.word(n); self.op(Op::BindM(n)); } E::Index(o, i) => { self.ex(o)?; self.ex(i)?; self.op(Op::BindI); } _ => {}
            },
        } Ok(())
    }
}
