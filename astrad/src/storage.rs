//! What disks hang on. When none is seen, everything is asked once more; and
//! what the computer says about it then is told, so that somebody can help.
use ground::parts::{self, Pci};
use serde_json::{json, Value};
use std::path::Path;
use std::process::{Command, Stdio};

/// Drivers that are asked for by their names, should nobody have thought of them.
const DRIVERS: [&str; 15] = ["vmd", "nvme", "ahci", "ata_piix", "ufshcd_pci", "intel_lpss_pci", "sdhci_pci", "sdhci_acpi", "rtsx_pci_sdmmc", "mmc_block", "sd_mod", "megaraid_sas", "mpt3sas", "virtio_blk", "virtio_scsi"];
/// SATA, NVMe, RAID, SAS, UFS (class 1), and slots and chips for memory cards (8.5).
pub fn holds(d: &Pci) -> bool { d.class >> 8 == 1 || d.class == 0x805 }
/// Intel puts disks behind a controller of its own (VMD): what is behind it has a bus of its own, "10000:e1:00.0".
fn behind(d: &Pci) -> bool { d.at.split(':').next().is_some_and(|n| n.len() > 4) }

/// Why there is no disk: the first of these that is true.
/// "hidden": the firmware keeps it for a driver that only Windows has, or behind a controller that does not open.
/// "driver": nobody here knows what it hangs on. "silent": it is known, and does not answer. "none": there is nothing.
fn why(l: &[(Pci, u32)]) -> &'static str {
    let intel = |d: &Pci| d.maker == 0x8086 && d.class == 0x104; let door = |d: &Pci| intel(d) && !behind(d);
    if l.iter().any(|x| x.1 > 0) || l.iter().any(|x| door(&x.0)) && !l.iter().any(|x| behind(&x.0)) { return "hidden"; }
    let l: Vec<&Pci> = l.iter().map(|x| &x.0).filter(|d| d.class != 0x805).collect(); if l.is_empty() { "none" } else if l.iter().any(|d| d.by.is_empty()) { "driver" } else { "silent" }
}
fn read(p: impl AsRef<Path>) -> String { ground::text(p) }
fn run(p: &str, a: &[&str]) { let _ = Command::new(p).args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
/// NVMe disks that an Intel SATA controller in RAID mode has taken away (the kernel counts them).
fn taken(d: &Pci) -> u32 { read(d.place().join("remapped_nvme")).parse().unwrap_or(0) }

/// Everything once more: drivers for what has none, the buses, the ports.
pub fn wake() -> Value {
    let bare: Vec<String> = parts::bus().iter().filter(|d| holds(d) && d.by.is_empty()).map(|d| read(d.place().join("modalias"))).filter(|m| !m.is_empty()).collect();
    for m in bare.iter().map(String::as_str).chain(DRIVERS) { run("modprobe", &["-b", "-q", m]); }
    let _ = std::fs::write("/sys/bus/pci/rescan", "1"); for e in std::fs::read_dir("/sys/class/scsi_host").into_iter().flatten().flatten() { let _ = std::fs::write(e.path().join("scan"), "- - -"); }
    // (what is behind a controller comes a moment after it)
    for _ in 0..3 { std::thread::sleep(std::time::Duration::from_millis(700)); run("udevadm", &["settle", "--timeout=6"]); }
    let v: Vec<(Pci, u32)> = parts::bus().into_iter().filter(holds).map(|d| { let n = taken(&d); (d, n) }).collect(); let ids = parts::names();
    let mut lines: Vec<String> = v.iter().map(|(d, n)| line(d, parts::called(&ids, d.maker, d.id), *n)).collect(); lines.extend(crate::parts::said(12, &["vmd ", "nvme", "ahci ", "ata", "ufshcd", "mmc", "sdhci", "DMAR"])); let w = why(&v);
    crate::log(&format!("disks: none is seen ({w}): {}", lines.join(" | "))); json!({ "why": w, "lines": lines })
}
/// "10000:e1:00.0 144d:a80a NVMe SSD Controller: nvme"
fn line(d: &Pci, name: Option<String>, taken: u32) -> String { format!("{} {} {}: {}{}", d.at.trim_start_matches("0000:"), d.number(), name.unwrap_or_default(), if d.by.is_empty() { "no driver" } else { &d.by }, if taken > 0 { format!(", {taken} NVMe hidden") } else { String::new() }) }
/// For the report about this computer.
pub fn lines(ids: &str) -> Vec<String> { parts::bus().iter().filter(|d| holds(d)).map(|d| line(d, parts::called(ids, d.maker, d.id), taken(d))).collect() }

#[cfg(test)]
mod tests {
    use super::*;
    fn d(at: &str, class: u32, maker: u16, by: &str) -> (Pci, u32) { (Pci { at: at.into(), class, maker, id: 0x467f, by: by.into(), first: false }, 0) }
    #[test] fn reasons() {
        let door = d("0000:00:0e.0", 0x104, 0x8086, "vmd"); let sata = d("0000:00:17.0", 0x106, 0x8086, "ahci"); let card = d("0000:02:00.0", 0x805, 0x17a0, "sdhci-pci");
        assert_eq!(why(&[]), "none"); assert_eq!(why(&[card.clone()]), "none"); assert_eq!(why(&[sata.clone(), card]), "silent"); assert_eq!(why(&[door.clone(), sata.clone()]), "hidden");
        assert_eq!(why(&[door, d("10000:e1:00.0", 0x108, 0x144d, "nvme")]), "silent"); assert_eq!(why(&[d("0000:03:00.0", 0x107, 0x1000, "")]), "driver"); let mut t = sata; t.1 = 1; assert_eq!(why(&[t.clone()]), "hidden");
        assert_eq!(line(&t.0, Some("SATA".into()), 1), "00:17.0 8086:467f SATA: ahci, 1 NVMe hidden");
    }
}
