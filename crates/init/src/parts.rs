//! The parts of this computer, as the kernel shows them in /sys, and the names
//! people know them by (pci.ids).
use crate::text;
use std::fs;
use std::path::{Path, PathBuf};

/// One device of the PCI bus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pci { pub at: String, pub class: u32, pub maker: u16, pub id: u16, /// the driver that has it
    pub by: String, /// the screen of the firmware was on this card
    pub first: bool }
impl Pci { pub fn number(&self) -> String { format!("{:04x}:{:04x}", self.maker, self.id) } pub fn graphics(&self) -> bool { self.class >> 8 == 3 } pub fn place(&self) -> PathBuf { Path::new("/sys/bus/pci/devices").join(&self.at) } }
fn hex(p: PathBuf) -> Option<u32> { u32::from_str_radix(text(p).trim_start_matches("0x"), 16).ok() }
/// The name of the driver of a device.
pub fn driver(d: &Path) -> String { fs::read_link(d.join("driver")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default() }
pub fn bus() -> Vec<Pci> {
    let mut v: Vec<Pci> = fs::read_dir("/sys/bus/pci/devices").into_iter().flatten().flatten().filter_map(|e| { let d = e.path(); Some(Pci { at: e.file_name().to_string_lossy().into(), class: hex(d.join("class"))? >> 8, maker: hex(d.join("vendor"))? as u16, id: hex(d.join("device"))? as u16, by: driver(&d), first: text(d.join("boot_vga")) == "1" || text(d.join("boot_display")) == "1" }) }).collect(); v.sort_by(|a, b| a.at.cmp(&b.at)); v
}
/// What pci.ids calls a device: "GM107M [GeForce GTX 860M]".
pub fn called(ids: &str, maker: u16, id: u16) -> Option<String> {
    let mut l = ids.lines().skip_while(|l| !l.strip_prefix(&format!("{maker:04x}")).is_some_and(|r| r.starts_with(' '))).skip(1); let k = format!("\t{id:04x}"); l.by_ref().take_while(|l| l.starts_with('\t') || l.is_empty() || l.starts_with('#')).find_map(|l| l.strip_prefix(&k)).map(|n| n.trim().to_string()).filter(|n| !n.is_empty())
}
pub fn names() -> String { ["/usr/share/misc/pci.ids", "/usr/share/hwdata/pci.ids"].iter().map(|f| fs::read(f).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()).find(|t| !t.is_empty()).unwrap_or_default() }

/// A network card: its name in the system, whether it is wireless, and where it is.
#[derive(Clone, Debug, PartialEq)] pub struct Net { pub name: String, pub air: bool, pub at: PathBuf }
pub fn nets() -> Vec<Net> { let mut v: Vec<Net> = fs::read_dir("/sys/class/net").into_iter().flatten().flatten().filter_map(|e| { let d = e.path(); let at = fs::canonicalize(d.join("device")).ok()?; Some(Net { name: e.file_name().to_string_lossy().into(), air: d.join("wireless").exists() || d.join("phy80211").exists(), at }) }).collect(); v.sort_by(|a, b| a.name.cmp(&b.name)); v }

/// A device on USB: (where, "046d:c31c", what it calls itself, the drivers of its parts).
pub fn usb() -> Vec<(String, String, String, Vec<String>)> {
    let mut v: Vec<(String, String, String, Vec<String>)> = vec![]; for e in fs::read_dir("/sys/bus/usb/devices").into_iter().flatten().flatten() { let d = e.path(); let n = e.file_name().to_string_lossy().into_owned(); let g = |k: &str| text(d.join(k)); let (a, b) = (g("idVendor"), g("idProduct")); if a.len() != 4 { continue; }
        let mut by: Vec<String> = fs::read_dir(&d).into_iter().flatten().flatten().filter(|i| i.file_name().to_string_lossy().starts_with(&format!("{n}:"))).map(|i| driver(&i.path())).filter(|x| !x.is_empty()).collect(); by.sort(); by.dedup(); v.push((n, format!("{a}:{b}"), format!("{} {}", g("manufacturer"), g("product")).trim().to_string(), by)); } v.sort(); v
}
/// Is there something to type or to point with? (From /proc/bus/input/devices.)
pub fn hands(input: &str) -> bool { input.split("\n\n").any(|d| { let g = |k: &str| d.lines().find_map(|l| l.strip_prefix(k)).unwrap_or(""); let h = g("H: Handlers="); let n = g("N: Name="); let port = g("P: Phys=").starts_with("isa0060/serio0"); h.split_whitespace().any(|w| w.starts_with("mouse") && !port) || h.contains("kbd") && g("B: KEY=").split_whitespace().count() > 3 && !port && !n.contains("Button") && !n.contains("Video Bus") }) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_name() { let t = "# x\n10de  NVIDIA Corporation\n\t1392  GM107M [GeForce GTX 860M]\n\t\t1025 0867  Aspire\n\t25a2  GA107M [GeForce RTX 3050 Mobile]\n8086  Intel Corporation\n\t0416  4th Gen Core Processor Integrated Graphics Controller\nC 03  Display controller\n"; assert_eq!(called(t, 0x10de, 0x1392).as_deref(), Some("GM107M [GeForce GTX 860M]")); assert_eq!(called(t, 0x8086, 0x0416).as_deref(), Some("4th Gen Core Processor Integrated Graphics Controller")); assert_eq!(called(t, 0x10de, 0x0416), None); assert_eq!(called(t, 0x1002, 1), None); }
    #[test] fn somebody_can_type() {
        let port = "I: Bus=0011\nN: Name=\"AT Translated Set 2 keyboard\"\nP: Phys=isa0060/serio0/input0\nH: Handlers=sysrq kbd leds event0\nB: KEY=402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe\n"; let button = "I: Bus=0019\nN: Name=\"Power Button\"\nP: Phys=LNXPWRBN/button/input0\nH: Handlers=kbd event1\nB: KEY=10000000000000 0\n"; assert!(!hands(&format!("{port}\n{button}")));
        assert!(hands(&format!("{port}\nN: Name=\"USB Mouse\"\nP: Phys=usb-1\nH: Handlers=mouse0 event3\nB: KEY=70000 0 0 0 0\n"))); assert!(hands("N: Name=\"Keyboard\"\nP: Phys=usb-0000:00:14.0-1/input0\nH: Handlers=sysrq kbd leds event4\nB: KEY=1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe\n"));
    }
}
