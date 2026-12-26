use gfx::*;
fn main() { let i = Image::load(std::path::Path::new(&std::env::args().nth(1).unwrap())).unwrap(); for y in [0, 1, 2, 5, i.h - 12, i.h - 8, i.h - 4, i.h - 2, i.h - 1] { println!("{y}: {:08x} {:08x} {:08x}", i.px()[(y * i.w + 100) as usize], i.px()[(y * i.w + i.w / 2) as usize], i.px()[(y * i.w + i.w - 100) as usize]); } }
