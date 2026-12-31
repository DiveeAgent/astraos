//! Chess: the rules, and someone to play against. The board is 64 squares
//! from a8 (0) to h1 (63); white pieces are positive.
use std::time::{Duration, Instant};
pub mod book; pub mod fish; pub mod review;
pub const P: i8 = 1; pub const N: i8 = 2; pub const B: i8 = 3; pub const R: i8 = 4; pub const Q: i8 = 5; pub const K: i8 = 6;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move { pub from: u8, pub to: u8, pub into: i8 }
#[derive(Clone, PartialEq, Debug)]
pub struct Board { pub sq: [i8; 64], pub white: bool, /// K Q k q
    pub castle: u8, pub ep: i8, pub half: u16, pub full: u16, key: u64 }

const fn mix(mut x: u64) -> u64 { x = x.wrapping_add(0x9e3779b97f4a7c15); x = (x ^ x >> 30).wrapping_mul(0xbf58476d1ce4e5b9); x = (x ^ x >> 27).wrapping_mul(0x94d049bb133111eb); x ^ x >> 31 }
fn z(p: i8, s: usize) -> u64 { static T: std::sync::OnceLock<[u64; 13 * 64]> = std::sync::OnceLock::new(); T.get_or_init(|| std::array::from_fn(|i| mix(i as u64 + 1)))[(p + 6) as usize * 64 + s] }
const STEPS: [(i8, i8); 8] = [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)];
const JUMPS: [(i8, i8); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];
fn go(s: usize, d: (i8, i8)) -> Option<usize> { let (r, c) = (s as i8 / 8 + d.0, s as i8 % 8 + d.1); ((0..8).contains(&r) && (0..8).contains(&c)).then(|| (r * 8 + c) as usize) }
pub fn name(s: usize) -> String { format!("{}{}", (b'a' + (s % 8) as u8) as char, 8 - s / 8) }
pub fn square(s: &str) -> Option<usize> { let b = s.as_bytes(); (b.len() >= 2 && (b'a'..=b'h').contains(&b[0]) && (b'1'..=b'8').contains(&b[1])).then(|| (b'8' - b[1]) as usize * 8 + (b[0] - b'a') as usize) }
impl Move { pub fn text(&self) -> String { format!("{}{}{}", name(self.from as usize), name(self.to as usize), match self.into { N => "n", B => "b", R => "r", Q => "q", _ => "" }) } }

impl Board {
    pub fn start() -> Board { Board::read("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1").unwrap() }
    pub fn read(f: &str) -> Option<Board> {
        let f: Vec<&str> = f.split_whitespace().collect(); let mut sq = [0i8; 64]; let mut s = 0; for c in f.first()?.chars() { match c { '/' => {} '1'..='8' => s += c as usize - 48, _ => { let p = "pnbrqk".find(c.to_ascii_lowercase())? as i8 + 1; *sq.get_mut(s)? = if c.is_uppercase() { p } else { -p }; s += 1; } } } if s != 64 || sq.iter().filter(|p| **p == K).count() != 1 || sq.iter().filter(|p| **p == -K).count() != 1 { return None; }
        let white = f.get(1).is_none_or(|w| *w == "w"); let c = f.get(2).unwrap_or(&"-"); let castle = c.chars().fold(0, |a, x| a | match x { 'K' => 1, 'Q' => 2, 'k' => 4, 'q' => 8, _ => 0 }); let mut b = Board { sq, white, castle, ep: f.get(3).and_then(|s| square(s)).map_or(-1, |s| s as i8), half: f.get(4).and_then(|n| n.parse().ok()).unwrap_or(0), full: f.get(5).and_then(|n| n.parse().ok()).unwrap_or(1), key: 0 }; b.key = b.sum(); Some(b)
    }
    pub fn fen(&self) -> String { let mut o = String::new(); for r in 0..8 { let mut e = 0; for c in 0..8 { let p = self.sq[r * 8 + c]; if p == 0 { e += 1; continue; } if e > 0 { o += &e.to_string(); e = 0; } let l = b"pnbrqk"[(p.abs() - 1) as usize] as char; o.push(if p > 0 { l.to_ascii_uppercase() } else { l }); } if e > 0 { o += &e.to_string(); } if r < 7 { o.push('/'); } } let c: String = [(1, 'K'), (2, 'Q'), (4, 'k'), (8, 'q')].iter().filter(|x| self.castle & x.0 != 0).map(|x| x.1).collect(); format!("{o} {} {} {} {} {}", if self.white { 'w' } else { 'b' }, if c.is_empty() { "-".into() } else { c }, if self.ep < 0 { "-".into() } else { name(self.ep as usize) }, self.half, self.full) }
    fn sum(&self) -> u64 { (0..64).filter(|s| self.sq[*s] != 0).fold(0, |a, s| a ^ z(self.sq[s], s)) ^ self.side() }
    fn side(&self) -> u64 { mix(0x1000 + self.castle as u64) ^ mix(0x2000 + (self.ep + 1) as u64) ^ if self.white { 0x5bd1_e995_77aa_1234 } else { 0 } }
    pub fn key(&self) -> u64 { self.key }
    /// Whether the side `white` attacks this square.
    pub fn hits(&self, s: usize, white: bool) -> bool {
        let me = if white { 1 } else { -1 }; let d = if white { 1 } else { -1 }; for c in [-1, 1] { if go(s, (d, c)).is_some_and(|t| self.sq[t] == P * me) { return true; } } if JUMPS.iter().any(|j| go(s, *j).is_some_and(|t| self.sq[t] == N * me)) { return true; }
        for (i, d) in STEPS.iter().enumerate() { let mut t = s; let mut near = true; while let Some(n) = go(t, *d) { t = n; let p = self.sq[t] * me; if p != 0 { if p == Q || p == if i < 4 { R } else { B } || near && p == K { return true; } break; } near = false; } } false
    }
    fn king(&self, white: bool) -> usize { let k = if white { K } else { -K }; self.sq.iter().position(|p| *p == k).unwrap_or(0) }
    pub fn check(&self) -> bool { self.hits(self.king(self.white), !self.white) }
    /// The board after a move; nothing is checked.
    pub fn after(&self, m: Move) -> Board {
        let mut b = self.clone(); b.key ^= self.side(); let (f, t) = (m.from as usize, m.to as usize); let p = b.sq[f]; let me = p.signum(); let mut put = |s: usize, p: i8| { if b.sq[s] != 0 { b.key ^= z(b.sq[s], s); } b.sq[s] = p; if p != 0 { b.key ^= z(p, s); } }; let took = self.sq[t] != 0;
        put(f, 0); put(t, if m.into != 0 { m.into * me } else { p }); if p.abs() == P && self.ep == t as i8 { put((t as i8 + 8 * me) as usize, 0); } if p.abs() == K && f.abs_diff(t) == 2 { let (a, z) = if t > f { (t + 1, t - 1) } else { (t - 2, t + 1) }; put(a, 0); put(z, R * me); }
        b.ep = if p.abs() == P && f.abs_diff(t) == 16 { ((f + t) / 2) as i8 } else { -1 }; for (s, k) in [(60, 3), (63, 1), (56, 2), (4, 12), (7, 4), (0, 8)] { if f == s || t == s { b.castle &= !k; } } b.half = if took || p.abs() == P { 0 } else { b.half + 1 }; if !self.white { b.full += 1; } b.white = !self.white; b.key ^= b.side(); b
    }
    fn raw(&self, only_takes: bool) -> Vec<Move> {
        let me = if self.white { 1 } else { -1 }; let mut v = Vec::with_capacity(48);
        for f in 0..64 { let p = self.sq[f] * me; if p <= 0 { continue; } let mut add = |t: usize, into: i8| v.push(Move { from: f as u8, to: t as u8, into }); match p {
            P => { let last = if self.white { 0 } else { 7 }; let mut put = |t: usize| if t / 8 == last { for k in [Q, N, R, B] { add(t, k); } } else { add(t, 0) }; let d = -me; for c in [-1, 1] { if let Some(t) = go(f, (d, c)) { if self.sq[t] * me < 0 || self.ep == t as i8 { put(t); } } } if let Some(t) = go(f, (d, 0)).filter(|t| self.sq[*t] == 0) { if !only_takes || t / 8 == last { put(t); } if !only_takes && f / 8 == if self.white { 6 } else { 1 } { if let Some(t) = go(t, (d, 0)).filter(|t| self.sq[*t] == 0) { put(t); } } } }
            N | K => { for d in if p == N { &JUMPS } else { &STEPS } { if let Some(t) = go(f, *d) { let q = self.sq[t] * me; if q < 0 || q == 0 && !only_takes { add(t, 0); } } } if p == K && !only_takes { let home = if self.white { 60 } else { 4 }; let c = if self.white { self.castle } else { self.castle >> 2 }; if f == home && c & 3 != 0 && !self.hits(f, !self.white) { if c & 1 != 0 && self.sq[f + 1] == 0 && self.sq[f + 2] == 0 && self.sq[f + 3] == R * me && !self.hits(f + 1, !self.white) { add(f + 2, 0); } if c & 2 != 0 && self.sq[f - 1] == 0 && self.sq[f - 2] == 0 && self.sq[f - 3] == 0 && self.sq[f - 4] == R * me && !self.hits(f - 1, !self.white) { add(f - 2, 0); } } } }
            _ => for (i, d) in STEPS.iter().enumerate() { if p == R && i > 3 || p == B && i < 4 { continue; } let mut t = f; while let Some(n) = go(t, *d) { t = n; let q = self.sq[t] * me; if q > 0 { break; } if q < 0 || !only_takes { add(t, 0); } if q < 0 { break; } } } } } v
    }
    fn fair(&self, m: Move) -> Option<Board> { let b = self.after(m); (!b.hits(b.king(self.white), !self.white)).then_some(b) }
    pub fn moves(&self) -> Vec<Move> { self.raw(false).into_iter().filter(|m| self.fair(*m).is_some()).collect() }
    pub fn find(&self, s: &str) -> Option<Move> { self.moves().into_iter().find(|m| m.text() == s) }
    /// The other way round: what somebody has written.
    pub fn heard(&self, s: &str) -> Option<Move> { let t = |s: &str| s.trim_end_matches(['+', '#', '!', '?']).replace(['=', '0'], "").replace("ep", ""); let w = s.replace('0', "O"); let w = t(&w); self.moves().into_iter().find(|m| t(&self.say(*m)) == w) }
    /// How people write it: Nf3, exd5, O-O, Qh7#.
    pub fn say(&self, m: Move) -> String { let p = self.sq[m.from as usize].abs(); let took = self.sq[m.to as usize] != 0 || p == P && self.ep == m.to as i8; let b = self.after(m); let end = if !b.check() { "" } else if b.moves().is_empty() { "#" } else { "+" }; if p == K && m.from.abs_diff(m.to) == 2 { return format!("{}{end}", if m.to > m.from { "O-O" } else { "O-O-O" }); } let n = name(m.from as usize); let mut o = String::new(); if p == P { if took { o += &n[..1]; } } else { o.push(['?', '?', 'N', 'B', 'R', 'Q', 'K'][p as usize]); let twin: Vec<Move> = self.moves().into_iter().filter(|x| x.to == m.to && x.from != m.from && self.sq[x.from as usize].abs() == p).collect(); if !twin.is_empty() { if twin.iter().all(|x| x.from % 8 != m.from % 8) { o += &n[..1]; } else if twin.iter().all(|x| x.from / 8 != m.from / 8) { o += &n[1..]; } else { o += &n; } } } if took { o.push('x'); } o += &name(m.to as usize); if m.into != 0 { o.push('='); o.push(['?', '?', 'N', 'B', 'R', 'Q', '?'][m.into as usize]); } o + end }
    /// Nobody can win with what is left.
    pub fn bare(&self) -> bool { let l: Vec<(usize, i8)> = (0..64).filter(|s| self.sq[*s] != 0 && self.sq[*s].abs() != K).map(|s| (s, self.sq[s].abs())).collect(); match l.as_slice() { [] => true, [(_, N | B)] => true, l => l.iter().all(|x| x.1 == B) && l.iter().all(|x| (x.0 / 8 + x.0 % 8) % 2 == (l[0].0 / 8 + l[0].0 % 8) % 2) } }
    pub fn perft(&self, d: u32) -> u64 { if d == 0 { return 1; } self.raw(false).into_iter().filter_map(|m| self.fair(m)).map(|b| b.perft(d - 1)).sum() }
}

const WORTH: [i32; 7] = [0, 100, 320, 330, 500, 950, 0];
#[rustfmt::skip]
const MID: [[i8; 64]; 6] = [
 [0,0,0,0,0,0,0,0, 50,50,50,50,50,50,50,50, 10,10,20,30,30,20,10,10, 5,5,10,27,27,10,5,5, 0,0,5,25,25,0,0,0, 5,-5,-8,0,0,-10,-5,5, 5,10,10,-22,-22,10,10,5, 0,0,0,0,0,0,0,0],
 [-50,-40,-30,-30,-30,-30,-40,-50, -40,-20,0,0,0,0,-20,-40, -30,0,10,15,15,10,0,-30, -30,5,15,20,20,15,5,-30, -30,0,15,20,20,15,0,-30, -30,5,12,15,15,12,5,-30, -40,-20,0,5,5,0,-20,-40, -50,-35,-30,-30,-30,-30,-35,-50],
 [-20,-10,-10,-10,-10,-10,-10,-20, -10,0,0,0,0,0,0,-10, -10,0,5,10,10,5,0,-10, -10,5,5,10,10,5,5,-10, -10,0,12,10,10,12,0,-10, -10,10,10,10,10,10,10,-10, -10,8,0,2,2,0,8,-10, -20,-10,-12,-10,-10,-12,-10,-20],
 [0,0,0,0,0,0,0,0, 5,10,10,10,10,10,10,5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, -5,0,0,0,0,0,0,-5, 0,0,3,7,7,5,0,0],
 [-20,-10,-10,-5,-5,-10,-10,-20, -10,0,0,0,0,0,0,-10, -10,0,5,5,5,5,0,-10, -5,0,5,5,5,5,0,-5, 0,0,5,5,5,5,0,-5, -10,5,5,5,5,5,0,-10, -10,0,5,0,0,0,0,-10, -20,-10,-10,-5,-5,-10,-10,-20],
 [-30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -30,-40,-40,-50,-50,-40,-40,-30, -20,-30,-30,-40,-40,-30,-30,-20, -10,-20,-20,-20,-20,-20,-20,-10, 20,20,-5,-10,-10,-5,20,20, 20,32,12,0,0,10,32,20]];
fn end_king(s: usize) -> i32 { let (r, c) = ((s / 8) as i32, (s % 8) as i32); 30 - 10 * ((2 * r - 7).abs() + (2 * c - 7).abs()) / 2 }
/// How good it is for the one whose turn it is.
pub fn worth(b: &Board) -> i32 {
    let heavy: i32 = b.sq.iter().filter(|p| !matches!(p.abs(), P | K | 0)).map(|p| WORTH[p.unsigned_abs() as usize]).sum(); let late = heavy < 2600; let mut v = 0; let mut pawns = [[0i32; 8]; 2]; let mut bishops = [0; 2];
    for s in 0..64 { let p = b.sq[s]; if p == 0 { continue; } let w = p > 0; let at = if w { s } else { s ^ 56 }; let k = p.unsigned_abs() as usize; let x = WORTH[k] + if k == K as usize && late { end_king(s) } else { MID[k - 1][at] as i32 }; if k == P as usize { pawns[!w as usize][s % 8] += 1; let free = (0..8).all(|r| (-1..=1).all(|d| { let c = (s % 8) as i32 + d; !(0..8).contains(&c) || !(if w { r < s / 8 } else { r > s / 8 }) || b.sq[r * 8 + c as usize] != if w { -P } else { P } })); if free { let far = 7 - (at / 8) as i32; v += if w { far * far * 3 } else { -far * far * 3 }; } } if k == B as usize { bishops[!w as usize] += 1; } v += if w { x } else { -x }; }
    for (i, m) in [(0, 1), (1, -1)] { if bishops[i] > 1 { v += 35 * m; } for c in 0..8 { let n = pawns[i][c]; if n > 1 { v -= 14 * (n - 1) * m; } if n > 0 && (c == 0 || pawns[i][c - 1] == 0) && (c == 7 || pawns[i][c + 1] == 0) { v -= 12 * m; } } for s in (0..64).filter(|s| b.sq[*s] == R * m as i8) { let c = s % 8; if pawns[i][c] == 0 { v += if pawns[1 - i][c] == 0 { 24 } else { 12 } * m; } } } if b.white { v + 8 } else { 8 - v }
}
struct Think { end: Instant, nodes: u64, stop: bool, table: Vec<(u64, i32, i8, u8, Move)>, kill: [[Option<Move>; 2]; 64], hist: Vec<i32>, line: Vec<u64> }
const MATE: i32 = 30000; const NIL: Move = Move { from: 0, to: 0, into: 0 };
impl Think {
    fn quiet(&mut self, b: &Board, mut a: i32, z: i32, d: i32) -> i32 { self.nodes += 1; let v = worth(b); if v >= z || d == 0 { return v; } a = a.max(v); let mut l = b.raw(true); l.sort_by_key(|m| b.sq[m.from as usize].abs() as i32 - 16 * b.sq[m.to as usize].abs() as i32 - m.into as i32 * 8); for m in l { if m.into == 0 && v + WORTH[b.sq[m.to as usize].unsigned_abs() as usize] + 180 < a { continue; } let Some(n) = b.fair(m) else { continue }; let x = -self.quiet(&n, -z, -a, d - 1); if x >= z { return x; } a = a.max(x); } a }
    fn look(&mut self, b: &Board, mut d: i32, mut a: i32, z: i32, ply: usize, may_pass: bool) -> i32 {
        self.nodes += 1; if self.nodes & 1023 == 0 && Instant::now() > self.end { self.stop = true; } if self.stop { return 0; } if ply > 0 && (b.half >= 100 || b.bare() || self.line.contains(&b.key)) { return 0; } let check = b.check(); if check { d += 1; } if d <= 0 || ply > 60 { return self.quiet(b, a, z, 10); }
        let i = (b.key as usize) & (self.table.len() - 1); let e = self.table[i]; let mut best_m = NIL; if e.0 == b.key { best_m = e.4; if e.2 as i32 >= d && ply > 0 { let v = if e.1 > MATE - 200 { e.1 - ply as i32 } else if e.1 < 200 - MATE { e.1 + ply as i32 } else { e.1 }; if e.3 == 0 || e.3 == 1 && v >= z || e.3 == 2 && v <= a { return v; } } }
        if may_pass && !check && d >= 3 && z < MATE - 200 && b.sq.iter().any(|p| p.signum() == if b.white { 1 } else { -1 } && !matches!(p.abs(), P | K)) && worth(b) >= z { let mut n = b.clone(); n.key ^= n.side(); n.white = !n.white; n.ep = -1; n.key ^= n.side(); let v = -self.look(&n, d - 3, -z, 1 - z, ply + 1, false); if v >= z && !self.stop { return v.min(MATE - 200); } }
        let mut l: Vec<(i32, Move)> = b.raw(false).into_iter().map(|m| { let t = b.sq[m.to as usize].abs() as i32; let s = if m == best_m { 1 << 30 } else if t != 0 || m.into != 0 { (1 << 20) + t * 64 + m.into as i32 * 32 - b.sq[m.from as usize].abs() as i32 } else if self.kill[ply.min(63)].contains(&Some(m)) { 1 << 19 } else { self.hist[m.from as usize * 64 + m.to as usize].min(1 << 18) }; (-s, m) }).collect(); l.sort_by_key(|x| x.0);
        let (from, mut best, mut n) = (a, -MATE * 2, 0); self.line.push(b.key);
        for (_, m) in l { let Some(c) = b.fair(m) else { continue }; n += 1; let still = b.sq[m.to as usize] == 0 && m.into == 0; let mut v; if n == 1 { v = -self.look(&c, d - 1, -z, -a, ply + 1, true); } else { let less = if still && n > 4 && d >= 3 && !check { 1 + (n > 12) as i32 } else { 0 }; v = -self.look(&c, d - 1 - less, -a - 1, -a, ply + 1, true); if v > a && less > 0 { v = -self.look(&c, d - 1, -a - 1, -a, ply + 1, true); } if v > a && v < z { v = -self.look(&c, d - 1, -z, -a, ply + 1, true); } } if self.stop { break; } if v > best { best = v; best_m = m; } a = a.max(v); if a >= z { if still { let k = &mut self.kill[ply.min(63)]; if k[0] != Some(m) { k[1] = k[0]; k[0] = Some(m); } self.hist[m.from as usize * 64 + m.to as usize] += d * d; } break; } }
        self.line.pop(); if self.stop { return 0; } if n == 0 { return if check { ply as i32 - MATE } else { 0 }; } let keep = if best > MATE - 200 { best + ply as i32 } else if best < 200 - MATE { best - ply as i32 } else { best }; self.table[i] = (b.key, keep, d as i8, if best >= z { 1 } else if best <= from { 2 } else { 0 }, best_m); best
    }
}
/// The move to play and what the position is worth. `level` 1 (a child) to 10.
pub fn think(b: &Board, before: &[u64], level: u32, seed: u64) -> Option<(Move, i32)> {
    let l = b.moves(); if l.is_empty() { return None; } let level = level.clamp(1, 10); let deep = [1, 1, 2, 3, 4, 5, 6, 8, 12, 40][level as usize - 1]; let time = [100, 150, 200, 300, 400, 600, 900, 1300, 2000, 3500][level as usize - 1]; let slack = [260, 150, 90, 50, 28, 14, 6, 0, 0, 0][level as usize - 1];
    let mut t = Think { end: Instant::now() + Duration::from_millis(time), nodes: 0, stop: false, table: vec![(0, 0, 0, 0, NIL); 1 << 18], kill: [[None; 2]; 64], hist: vec![0; 4096], line: before.to_vec() };
    if slack > 0 { let mut v: Vec<(i32, Move)> = l.iter().enumerate().map(|(i, m)| { let x = -t.look(&b.after(*m), deep - 1, -MATE * 2, MATE * 2, 1, true); (x + (mix(seed ^ (i as u64 * 7919)) % slack as u64) as i32, *m) }).collect(); v.sort_by_key(|x| -x.0); return v.first().map(|x| (x.1, x.0)); }
    let mut best = (l[0], 0); for d in 1..=deep { let v = t.look(b, d, -MATE * 2, MATE * 2, 0, false); let e = t.table[(b.key as usize) & (t.table.len() - 1)]; if t.stop { break; } if e.0 == b.key && l.contains(&e.4) { best = (e.4, v); } if v.abs() > MATE - 200 { break; } } Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    // the numbers everybody finds (chessprogramming.org/Perft_Results)
    #[test] fn counts() { for (f, d, n) in [("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 5, 4865609), ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 4, 4085603), ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 5, 674624), ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 4, 422333), ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 4, 2103487)] { let b = Board::read(f).unwrap(); assert_eq!(b.fen(), f); assert_eq!(b.perft(d), n, "{f}"); } }
    #[test] fn keys() { let mut b = Board::start(); for m in ["e2e4", "a7a6", "e4e5", "d7d5", "e5d6", "g8f6", "g1f3", "b8c6", "f1c4", "c8e6", "e1g1"] { let m = b.find(m).unwrap(); b = b.after(m); assert_eq!(b.key, b.sum()); } assert_eq!(b.sq[61], R); }
    #[test] fn mates() { for (f, m) in [("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", "a1a8"), ("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4", "h5f7")] { let b = Board::read(f).unwrap(); for l in [8, 10] { assert_eq!(think(&b, &[], l, 1).unwrap().0.text(), m); } let m = b.find(m).unwrap(); assert!(b.say(m).ends_with('#')); } }
    #[test] fn names() { let b = Board::start(); assert_eq!(b.say(b.find("g1f3").unwrap()), "Nf3"); assert!(Board::read("8/8/4k3/8/8/3BK3/8/8 w - - 0 1").unwrap().bare()); }
    #[test] fn stronger() { let mut b = Board::start(); let mut seen = vec![]; for i in 0..160 { let Some((m, _)) = think(&b, &seen, if b.white { 8 } else { 1 }, i) else { break }; seen.push(b.key); b = b.after(m); if b.half > 90 { break; } } assert!(b.moves().is_empty() && b.check() && !b.white, "{}", b.fen()); }
}
