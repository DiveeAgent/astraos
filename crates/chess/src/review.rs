//! What a move was worth. Not how many pawns it lost counts, but how much of the
//! chance to win: a pawn matters less when one is a queen ahead.
use crate::{fish::Line, *};
/// Out of 100, for whoever the number is for.
pub fn chance(cp: i32) -> f32 { 100.0 / (1.0 + (-0.00368208 * cp.clamp(-2000, 2000) as f32).exp()) }
#[derive(Clone, Debug)]
pub struct Said { /// brilliant, great, best, excellent, good, book, forced, inaccuracy, mistake, blunder
    pub label: &'static str, /// the chance before and after, for whoever moved
    pub before: f32, pub after: f32, /// out of 100
    pub exact: f32, /// a mate in so many was not seen, or the present of the other was not taken
    pub mate: i32, pub missed: bool }
fn value(p: i8) -> i32 { [0, 100, 300, 310, 500, 900, 0][p.unsigned_abs() as usize] }
/// What whoever is to move wins by taking on a square, when both go on taking there.
fn swap(b: &Board, to: u8) -> i32 { let Some(m) = b.moves().into_iter().filter(|m| m.to == to && (m.into == 0 || m.into == Q)).min_by_key(|m| value(b.sq[m.from as usize]) + if b.sq[m.from as usize].abs() == K { 2000 } else { 0 }) else { return 0 }; (value(b.sq[to as usize]) - swap(&b.after(m), to)).max(0) }
/// Whether something is given away with this move: more can be taken than it took.
pub fn gives(b: &Board, m: Move) -> bool { let took = value(b.sq[m.to as usize]); let c = b.after(m); let me = if b.white { 1 } else { -1 }; let left = c.moves(); (0..64u8).filter(|s| { let p = c.sq[*s as usize] * me; p > P && p != K && left.iter().any(|x| x.to == *s) }).map(|s| swap(&c, s)).max().unwrap_or(0) - took >= 180 }
/// `lines`: the best ways that there were (two are enough); `next`: the best answer to what was played; `before`: how the move before it was called.
pub fn judge(b: &Board, m: Move, lines: &[Line], next: Option<&Line>, book: bool, before: &str, last: Option<Move>) -> Said {
    let c = b.after(m); let over = c.moves().is_empty(); let top = lines.first().map_or(0, |l| l.cp()); let is = lines.iter().position(|l| l.moves.first().is_some_and(|x| *x == m.text()));
    let got = if over { if c.check() { 10_000 } else { 0 } } else { next.map_or(top, |l| -l.cp()) }; let got = if is == Some(0) { got.max(top) } else { got.min(top.max(got.min(top + 15))) }; let (w, a) = (chance(top), chance(got)); let lost = (w - a).max(0.0); let second = lines.get(1).map(|l| chance(l.cp()));
    let alone = second.map_or(0.0, |s| w - s); let back = last.is_some_and(|l| l.to == m.to && b.sq[m.to as usize] != 0); let mate = lines.first().and_then(|l| l.mate).filter(|n| *n > 0 && got < 9000).unwrap_or(0);
    let label = if b.moves().len() == 1 { "forced" } else if book { "book" } else if is == Some(0) || lost < 0.4 && c.check() && over { if a >= 50.0 && second.unwrap_or(0.0) < 95.0 && !b.check() && gives(b, m) { "brilliant" } else if alone >= 10.0 && a >= 40.0 && !back { "great" } else { "best" } } else if lost < 2.0 { "excellent" } else if lost < 5.0 { "good" } else if lost < 10.0 { "inaccuracy" } else if lost < 20.0 { "mistake" } else { "blunder" };
    let exact = if matches!(label, "book" | "forced") { 100.0 } else { (103.1668 * (-0.04354 * lost).exp() - 3.1669).clamp(0.0, 100.0) };
    Said { label, before: w, after: a, exact, mate, missed: lost >= 10.0 && (mate > 0 || matches!(before, "mistake" | "blunder")) }
}
/// Of all moves of one side: how exact they were, between the plain middle and the one that punishes the worst.
pub fn whole(l: &[f32]) -> f32 { if l.is_empty() { return 0.0; } let n = l.len() as f32; let mean = l.iter().sum::<f32>() / n; let harm = n / l.iter().map(|x| 1.0 / x.max(4.0)).sum::<f32>(); (mean + harm) / 2.0 }

#[cfg(test)]
mod tests { use super::*;
    fn line(cp: i32, m: &str) -> Line { Line { worth: cp, mate: None, deep: 9, moves: vec![m.into()] } }
    #[test] fn labels() {
        let b = Board::start(); let m = |s: &str| b.find(s).unwrap(); let l = [line(30, "e2e4"), line(28, "d2d4")]; let j = |x: &str, after: i32| judge(&b, m(x), &l, Some(&line(-after, "e7e5")), false, "", None).label;
        assert_eq!([j("e2e4", 30), j("d2d4", 26), j("g1f3", -20), j("a2a3", -50), j("f2f3", -150), j("g2g4", -400)], ["best", "excellent", "good", "inaccuracy", "mistake", "blunder"]); assert_eq!(judge(&b, m("g2g4"), &l, Some(&line(90, "d7d5")), true, "", None).label, "book");
        assert!((chance(0) - 50.0).abs() < 0.01 && chance(300) > 74.0 && chance(-300) < 26.0);
    }
    /// The queen is given for a mate that nobody can stop (the end of the Opera Game).
    #[test] fn a_present() {
        let b = Board::read("4kb1r/p2n1ppp/4q3/4p1B1/4P3/1Q6/PPP2PPP/2KR4 w k - 1 16").unwrap(); let m = b.find("b3b8").unwrap(); assert!(gives(&b, m)); let mut l = line(0, "b3b8"); l.mate = Some(2); let mut n = line(0, "d7b8"); n.mate = Some(-1); let s = judge(&b, m, &[l.clone(), line(150, "b3e6")], Some(&n), false, "", None); assert_eq!(s.label, "brilliant");
        let q = b.find("b3e6").unwrap(); let s = judge(&b, q, &[l, line(150, "b3e6")], Some(&line(-150, "f7e6")), false, "mistake", None); assert!(s.missed && s.mate == 2 && s.label == "blunder", "{s:?}"); assert!(!gives(&b, q)); assert!(whole(&[100.0, 100.0, 20.0]) < 74.0);
    }
}
