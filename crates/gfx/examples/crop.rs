// crop IN x y w h zoom OUT: a part of a picture, larger
use gfx::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let i = Image::load(std::path::Path::new(&a[1])).unwrap(); let n = |k: usize| a[k].parse::<i32>().unwrap(); let (x, y, w, h, z) = (n(2), n(3), n(4), n(5), n(6)); let mut o = vec![0; (w * h * z * z) as usize]; for v in 0..h * z { for u in 0..w * z { let (sx, sy) = (x + u / z, y + v / z); if sx < i.w && sy < i.h { o[(v * w * z + u) as usize] = i.px()[(sy * i.w + sx) as usize]; } } } std::fs::write(&a[7], Image::from(w * z, h * z, o).png()).unwrap(); }
