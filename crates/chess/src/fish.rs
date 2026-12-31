//! Stockfish (GPL-3, stockfishchess.org) as a program of its own beside ours,
//! asked in the way all engines of chess understand (UCI). Where it is not there,
//! our own engine answers, which sees less far.
use crate::*;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
/// One way to go on, for whoever is to move: worth in hundredths of a pawn, or in how many moves it is mate (negative: they are mated).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line { pub worth: i32, pub mate: Option<i32>, pub deep: u32, pub moves: Vec<String> }
impl Line { /// one number for both
    pub fn cp(&self) -> i32 { match self.mate { Some(n) => (10_000 - 10 * n.abs().min(500)) * if n > 0 { 1 } else { -1 }, None => self.worth.clamp(-4900, 4900) } } }
pub struct Fish { child: Child, to: ChildStdin, from: BufReader<ChildStdout> }
impl Drop for Fish { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
impl Fish {
    pub fn open(p: &std::path::Path) -> Option<Fish> { let mut child = Command::new(p).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?; let mut f = Fish { to: child.stdin.take()?, from: BufReader::new(child.stdout.take()?), child }; f.say("uci\nsetoption name Hash value 64\nsetoption name Threads value 1\nisready")?; f.until("readyok", |_| {})?; Some(f) }
    fn say(&mut self, s: &str) -> Option<()> { writeln!(self.to, "{s}").ok()?; self.to.flush().ok() }
    fn until(&mut self, end: &str, mut f: impl FnMut(&str)) -> Option<()> { loop { let mut l = String::new(); if self.from.read_line(&mut l).ok()? == 0 { return None; } let l = l.trim(); if l.starts_with(end) { return Some(()); } f(l); } }
    /// The best `n` ways, looked for so long.
    pub fn look(&mut self, fen: &str, n: usize, ms: u64) -> Option<Vec<Line>> { self.say(&format!("setoption name MultiPV value {n}\nposition fen {fen}\ngo movetime {ms}"))?; let mut o = vec![Line::default(); n]; self.until("bestmove", |l| if let Some((k, l)) = read(l) { if k >= 1 && k <= o.len() { o[k - 1] = l; } })?; o.retain(|l| !l.moves.is_empty()); Some(o) }
}
fn read(l: &str) -> Option<(usize, Line)> { if !l.starts_with("info ") || l.contains("bound") { return None; } let w: Vec<&str> = l.split_whitespace().collect(); let at = |k: &str| w.iter().position(|x| *x == k); let num = |i: usize| w.get(i)?.parse::<i32>().ok(); let s = at("score")?; let v = num(s + 2)?; let (worth, mate) = match w[s + 1] { "mate" => (0, Some(v)), _ => (v, None) }; Some((at("multipv").and_then(|i| num(i + 1)).unwrap_or(1) as usize, Line { worth, mate, deep: at("depth").and_then(|i| num(i + 1)).unwrap_or(0) as u32, moves: w[at("pv")? + 1..].iter().map(|m| m.to_string()).collect() })) }
/// Where the system and the apps for phones have it.
pub fn place() -> Option<std::path::PathBuf> { std::env::var_os("ASTRA_FISH").map(Into::into).into_iter().chain(["/System/Core/stockfish".into()]).chain(std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("stockfish")))).find(|p: &std::path::PathBuf| p.is_file()) }
/// The best ways to go on. One question at a time.
pub fn look(b: &Board, n: usize, ms: u64) -> Vec<Line> {
    static F: std::sync::Mutex<Option<Fish>> = std::sync::Mutex::new(None); if b.moves().is_empty() { return vec![]; } let mut f = F.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..2 { if f.is_none() { *f = place().and_then(|p| Fish::open(&p)); } let Some(x) = f.as_mut() else { break }; match x.look(&b.fen(), n, ms) { Some(l) if !l.is_empty() => return l, _ => *f = None } } drop(f);
    // (without it: every move a little, by ourselves)
    let deep = if ms < 400 { 7 } else { 9 }; let mut o: Vec<Line> = b.moves().into_iter().map(|m| { let c = b.after(m); let v = if c.moves().is_empty() { if c.check() { return Line { worth: 0, mate: Some(1), deep: 1, moves: vec![m.text()] }; } 0 } else { think(&c, &[], if deep > 7 { 6 } else { 5 }, 0).map_or(0, |x| -x.1) }; Line { worth: v, mate: None, deep, moves: vec![m.text()] } }).collect(); o.sort_by_key(|l| -l.cp()); o.truncate(n); o
}
#[test] fn reads_what_it_says() { let (k, l) = read("info depth 12 seldepth 18 multipv 2 score cp -31 nodes 1 nps 1 tbhits 0 time 9 pv e7e5 g1f3").unwrap(); assert_eq!((k, l.worth, l.deep, l.moves.len()), (2, -31, 12, 2)); let l = read("info depth 5 score mate -3 pv a2a3").unwrap().1; assert!(l.mate == Some(-3) && l.cp() < -9000); assert!(read("info depth 9 score cp 4 lowerbound pv a2a3").is_none()); assert!(read("info string hello").is_none()); }
