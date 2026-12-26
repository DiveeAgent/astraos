//! decode FOLDER TIMES: every picture of a folder, again and again. Says which could not be read, and why.
fn main() {
    let a: Vec<String> = std::env::args().collect(); let n: usize = a[2].parse().unwrap(); let mut l: Vec<_> = std::fs::read_dir(&a[1]).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "png")).collect(); l.sort(); let mut bad = 0;
    let first: Vec<Vec<u8>> = l.iter().map(|p| std::fs::read(p).unwrap()).collect();
    for i in 0..n { for (p, f) in l.iter().zip(&first) { match std::fs::read(p) { Ok(b) => { if b != *f { bad += 1; println!("{i} {}: other bytes ({} of {})", p.display(), b.len(), f.len()); } if gfx::Image::decode(&b).is_none() { bad += 1; println!("{i} {}: not decoded", p.display()); } } Err(e) => { bad += 1; println!("{i} {}: {e}", p.display()); } } } }
    println!("{} pictures {n} times, {bad} bad", l.len());
}
