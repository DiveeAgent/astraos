//! svgpng IN.svg OUT.png: draws an icon of ours (512 x 512).
fn main() { let a: Vec<String> = std::env::args().collect(); let i = gfx::image::Image::load(std::path::Path::new(&a[1])).expect("picture"); std::fs::write(&a[2], i.png()).expect("write"); println!("{} x {}", i.w, i.h); }
