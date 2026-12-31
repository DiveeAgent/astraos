//! The names of openings, and puzzles. Both are from lichess.org, who gave them
//! away (CC0): github.com/lichess-org/chess-openings, database.lichess.org.
use crate::*;
use std::collections::HashMap;
/// code|name|moves
const NAMES: &str = include_str!("openings.txt");
/// name|position|moves|how hard|what it is about: the first move is the one that leads there
const PUZZLES: &str = include_str!("puzzles.txt");
type Entry = (Option<(&'static str, &'static str)>, u32);
pub fn plain(s: &str) -> Option<Move> { let into = match s.as_bytes().get(4) { Some(b'q') => Q, Some(b'r') => R, Some(b'b') => B, Some(b'n') => N, _ => 0 }; Some(Move { from: square(s.get(..2)?)? as u8, to: square(s.get(2..4)?)? as u8, into }) }
/// Each place of an opening: what it is called, and how many ways lead on from it.
fn all() -> &'static HashMap<u64, Entry> {
    static A: std::sync::OnceLock<HashMap<u64, Entry>> = std::sync::OnceLock::new();
    A.get_or_init(|| { let mut o: HashMap<u64, Entry> = HashMap::new(); for l in NAMES.lines() { let mut p = l.split('|'); let (Some(c), Some(n), Some(m)) = (p.next(), p.next(), p.next()) else { continue }; let mut b = Board::start(); for m in m.split(' ') { let Some(m) = plain(m) else { break }; b = b.after(m); o.entry(b.key()).or_default().1 += 1; } o.entry(b.key()).or_default().0 = Some((c, n)); } o })
}
pub fn known(b: &Board) -> bool { all().contains_key(&b.key()) }
/// What a place is called: its code and its name.
pub fn name_of(b: &Board) -> Option<(&'static str, &'static str)> { all().get(&b.key())?.0 }
/// The opening of a game, and with how many moves it was left.
pub fn opening(moves: &[Move]) -> (Option<(&'static str, &'static str)>, usize) { let mut b = Board::start(); let mut o = (None, 0); for (i, m) in moves.iter().enumerate() { b = b.after(*m); let Some(e) = all().get(&b.key()) else { break }; o.1 = i + 1; if e.0.is_some() { o.0 = e.0; } } o }
/// Where one can go on from here within what is known, the most travelled first.
pub fn ways(b: &Board) -> Vec<(Move, u32, Option<(&'static str, &'static str)>)> { let mut v: Vec<_> = b.moves().into_iter().filter_map(|m| all().get(&b.after(m).key()).map(|e| (m, e.1, e.0))).collect(); v.sort_by_key(|x| std::cmp::Reverse(x.1)); v }
#[derive(Clone, Debug)]
pub struct Puzzle { pub id: &'static str, pub fen: &'static str, pub moves: Vec<&'static str>, pub hard: u32, pub about: Vec<&'static str> }
fn read(l: &'static str) -> Option<Puzzle> { let mut p = l.split('|'); Some(Puzzle { id: p.next()?, fen: p.next()?, moves: p.next()?.split(' ').collect(), hard: p.next()?.parse().ok()?, about: p.next()?.split(' ').collect() }) }
pub fn puzzle(id: &str) -> Option<Puzzle> { PUZZLES.lines().find(|l| l.split('|').next() == Some(id)).and_then(read) }
/// The same one for everybody on one day: neither easy nor very hard.
pub fn of_day(day: u64) -> Puzzle { let l: Vec<&str> = PUZZLES.lines().collect(); let n = l.len() as u64; (0..n).find_map(|i| read(l[(mix(day * 7 + i) % n) as usize]).filter(|p| (1100..1800).contains(&p.hard))).unwrap() }
/// One that fits, and was not among the last.
pub fn near(hard: u32, seed: u64, not: &[String]) -> Puzzle { let mut v: Vec<Puzzle> = PUZZLES.lines().filter_map(read).filter(|p| !not.iter().any(|n| n == p.id)).collect(); v.sort_by_key(|p| p.hard.abs_diff(hard)); let k = v.len().min(60); v.swap_remove((mix(seed) % k as u64) as usize) }

#[test] fn openings_and_puzzles() {
    let play = |s: &str| { let mut b = Board::start(); s.split(' ').map(|m| { let m = b.find(m).unwrap(); b = b.after(m); m }).collect::<Vec<_>>() }; let o = opening(&play("e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 h2h4 h7h5")); assert_eq!(o.0.unwrap().0, "C70"); assert!(o.0.unwrap().1.starts_with("Ruy Lopez")); assert_eq!(o.1, 6);
    assert!(ways(&Board::start())[0].1 > 500); let mut n = 0; for l in PUZZLES.lines() { let p = read(l).unwrap(); let mut b = Board::read(p.fen).unwrap(); for m in &p.moves { let m = b.find(m).unwrap(); b = b.after(m); } n += 1; } assert!(n > 3000);
    assert_eq!(of_day(20_000).id, of_day(20_000).id); assert_ne!(of_day(20_000).id, of_day(20_001).id); assert!(near(1500, 3, &[]).hard.abs_diff(1500) < 100);
}
