//! What this computer shows of its own parts, in lines short enough for a photo:
//! for a computer whose keyboard, mouse or network does nothing, so that nobody
//! can look for the reason in it. No address of a network card is among them.
use serde_json::{json, Value};

fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
fn names(d: &str) -> Vec<String> { let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); v.sort(); v }
/// Without colours, and without what follows "address".
fn plain(l: &str) -> String {
    let mut o = String::new(); let mut c = l.chars(); while let Some(x) = c.next() { if x == '\x1b' { for y in c.by_ref() { if y.is_ascii_alphabetic() { break; } } } else if !x.is_control() { o.push(x); } }
    if let Some(i) = o.find(", address ") { o.truncate(i); } o
}
/// The lines of the kernel's log that say something about USB, the network and the bus.
fn kernel(log: &str) -> Vec<String> {
    let l = log.lines().map(plain).filter(|l| !l.contains(": ether ")).map(|l| l.split_once("] ").map_or(l.clone(), |x| x.1.trim().to_string())).filter(|l| ["xhci", "usb", "vt-d:", "pci: "].iter().any(|k| l.starts_with(k)) || l.starts_with("irq: ") && l.contains(" uses ") || ["Ethernet", "Network controller", " at pci", ": link ", "unknown ASIC", "is new, taken for"].iter().any(|k| l.contains(k)));
    let mut v: Vec<String> = vec![]; for l in l { if !v.contains(&l) { v.push(l); } } v
}
/// The number people know: programs are told 100.5.21, so that none takes it for an old Linux.
fn release(r: &str) -> &str { let r = r.split('-').next().unwrap_or(r); if r.starts_with("100.") { &r[2..] } else { r } }
/// What the kernel has left out because its driver failed ("em0 failed, going on without it: ...").
fn failed(s: &str) -> Vec<String> { s.lines().map(plain).filter(|l| !l.trim().is_empty()).collect() }
/// Is there something to type or point with? (A PS/2 port is there even when nothing is in it: only a mouse on it answers.)
fn hands(usb: &str, log: &str, power: &[String]) -> bool { usb.contains("keyboard or pointer") || log.contains("PS/2 mouse on") || log.contains("touchpad:") || power.iter().any(|t| t == "Battery") }
pub fn look() -> Value {
    let usb = read("/proc/driver/usb"); let log = std::process::Command::new("dmesg").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default(); let power: Vec<String> = names("/sys/class/power_supply").iter().map(|n| read(&format!("/sys/class/power_supply/{n}/type"))).collect();
    let id = |k: &str| read(&format!("/sys/class/dmi/id/{k}")); let mut v = vec![format!("astraOS {}, FreeTNU {}", read("/etc/os-release").lines().find_map(|l| l.strip_prefix("VERSION_ID=")).unwrap_or("").trim_matches('"'), release(&read("/proc/sys/kernel/osrelease"))), ["board_vendor", "board_name", "bios_version", "bios_date"].iter().map(|k| id(k)).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "), read("/proc/cpuinfo").lines().find_map(|l| l.strip_prefix("model name")).map_or(String::new(), |l| l.trim_start_matches([' ', '\t', ':']).to_string())];
    v.extend(failed(&read("/proc/driver/failed"))); v.extend(usb.lines().map(|l| l.trim_end().to_string()).filter(|l| !l.ends_with("  empty")));
    let net: Vec<String> = names("/sys/class/net").into_iter().filter(|n| n != "lo" && n != "lo0").map(|n| format!("{n} {}", read(&format!("/sys/class/net/{n}/operstate")))).collect(); v.push(format!("network: {}", if net.is_empty() { "no card is used".into() } else { net.join(", ") }));
    let k = kernel(&log); v.extend(k); v.retain(|l| !l.trim().is_empty()); v.dedup();
    json!({ "hands": hands(&usb, &log, &power), "lines": v })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_log() {
        let l = "\x1b[32m[    1.46][0m vt-d: 1 units\n[    1.5] em0: ether 52:54:00:12:34:56\n[    1.6] re0 at pci3 dev 0 function 0: RTL8168H/8111H (0x5400), msi, address 52:54:00:12:34:56\n[    1.7] Run /sbin/init\n[    1.8] usb: 0 HID keyboard(s)\n";
        let k = kernel(&l.replace("[0m", "\x1b[0m")); assert_eq!(k, ["vt-d: 1 units", "re0 at pci3 dev 0 function 0: RTL8168H/8111H (0x5400), msi", "usb: 0 HID keyboard(s)"]);
    }
    #[test] fn the_number() { assert_eq!(release("100.5.21-freetnu"), "0.5.21"); assert_eq!(release("6.1"), "6.1"); }
    #[test] fn somebody_can_type() {
        assert!(!hands("vt-d: none\ncontroller 80:14.0", "input: AT Translated Set 2 keyboard on i8042", &["Mains".into()])); assert!(hands("  slot 1  046d:c31c  port 5, low speed, keyboard or pointer", "", &[])); assert!(hands("", "", &["Battery".into()])); assert!(hands("", "input: PS/2 mouse on i8042 aux port", &[]));
    }
}
