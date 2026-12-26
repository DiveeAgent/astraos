// On Windows a program carries its icon and its name in itself.
fn main() {
    println!("cargo:rerun-if-changed=icon.ico"); println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)] if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows") { let mut r = winresource::WindowsResource::new(); r.set_icon("icon.ico").set("ProductName", "Astra Code").set("FileDescription", "Astra Code").set("CompanyName", "astraOS").set("LegalCopyright", include_str!("../../assets/rights.txt").trim()); r.compile().expect("the icon"); }
}
