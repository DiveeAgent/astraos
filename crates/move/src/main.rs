//! astra-move: the last update of an astraOS that runs on FreeTNU. The bundle
//! that this program lies in is small; what it fetches is the image of the next
//! version, with Linux and Debian in it. The image is put on the disk, and the
//! boot loader is told to start its kernel: that one makes the system the next
//! version, with everything that people have (crates/init/src/early.rs), and
//! keeps what was there, so that it can come back. Nothing that runs now is
//! touched: until the very last step the computer starts as it always did.
//!
//! It is started by the hook of the update, with the number of the program that
//! brings updates: a hook that fails does not stop that one, so we do.
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Res<T> = Result<T, String>;
const NEXT: &str = "/.astra-next";
const WHAT: &str = "/System/Library/Astra/move/what";
const LOOK: &str = "/System/Library/Astra/move/limine.conf";
const ESP: &str = "/run/astra-esp";

fn text(p: impl AsRef<Path>) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// Said in the language of the computer: the program that shows it does not know these words.
fn word(k: usize, more: &str) -> String {
    const W: [(&str, [&str; 6]); 6] = [
        ("it", ["Spazio insufficiente sul disco: servono {} GB liberi", "Il server degli aggiornamenti non è raggiungibile. Riprova: il download riprende da dove si era fermato.", "L'aggiornamento scaricato è danneggiato. Riprova.", "La partizione di avvio non può essere scritta ({})", "Questo computer non può essere aggiornato: {}", "Scaricamento di astraOS con Linux"]),
        ("es", ["No hay espacio suficiente en el disco: se necesitan {} GB libres", "No se puede acceder al servidor de actualizaciones. Inténtalo de nuevo: la descarga continúa donde se detuvo.", "La actualización descargada está dañada. Inténtalo de nuevo.", "No se puede escribir en la partición de arranque ({})", "Este ordenador no se puede actualizar: {}", "Descargando astraOS con Linux"]),
        ("fr", ["Espace disque insuffisant : {} Go libres sont nécessaires", "Le serveur de mises à jour est injoignable. Réessayez : le téléchargement reprend là où il s'est arrêté.", "La mise à jour téléchargée est endommagée. Réessayez.", "La partition de démarrage ne peut pas être écrite ({})", "Cet ordinateur ne peut pas être mis à jour : {}", "Téléchargement d'astraOS avec Linux"]),
        ("de", ["Nicht genug Speicherplatz: {} GB müssen frei sein", "Der Updateserver ist nicht erreichbar. Versuche es erneut: Der Download wird fortgesetzt.", "Das geladene Update ist beschädigt. Versuche es erneut.", "Die Startpartition kann nicht beschrieben werden ({})", "Dieser Computer kann nicht aktualisiert werden: {}", "astraOS mit Linux wird geladen"]),
        ("pt", ["Espaço insuficiente no disco: são necessários {} GB livres", "O servidor de atualizações não está acessível. Tente novamente: o download continua de onde parou.", "A atualização baixada está danificada. Tente novamente.", "A partição de inicialização não pode ser gravada ({})", "Este computador não pode ser atualizado: {}", "Baixando o astraOS com Linux"]),
        ("en", ["There is not enough room on the disk: {} GB have to be free", "The update server cannot be reached. Try again: the download goes on where it stopped.", "The update that was downloaded is damaged. Try again.", "The startup partition cannot be written ({})", "This computer cannot be updated: {}", "Downloading astraOS with Linux"])];
    let l = text("/etc/locale.conf"); let l = l.lines().find_map(|l| l.strip_prefix("LANG=")).unwrap_or("en").trim_matches('"').get(..2).unwrap_or("en").to_string(); W.iter().find(|w| w.0 == l).unwrap_or(&W[5]).1[k].replace("{}", more)
}
fn gb(n: u64) -> String { format!("{:.1}", n as f64 / 1e9) }
fn step(k: f64) { println!("@progress {k:.2} {}", word(5, "")); let _ = std::io::stdout().flush(); }
fn free(at: &str) -> u64 { let c = std::ffi::CString::new(at).unwrap(); let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }
fn size(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |m| m.len()) }

/// What the bundle says about the image.
#[derive(Debug, Default, PartialEq)] struct What { version: String, file: String, size: u64, sum: String, room: u64, from: Vec<String> }
fn what(t: &str) -> Res<What> {
    let g = |k: &str| t.lines().filter_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(|v| v.trim().to_string()).collect::<Vec<_>>(); let one = |k: &str| g(k).into_iter().next().unwrap_or_default();
    let w = What { version: one("version"), file: one("file"), size: one("size").parse().unwrap_or(0), sum: one("sum"), room: one("room").parse().unwrap_or(0), from: g("from") }; if w.size == 0 || w.sum.len() != 64 || w.file.is_empty() || w.from.is_empty() { return Err("the bundle is not whole".into()); } Ok(w)
}

// ------------------------------------------------------------------ the image

/// Is it there, as long as it has to be? (Asked before anything of it is: the mirror does not bear a question for a
/// part of a file that is still on its way to it.)
fn there(url: &str, size: u64) -> bool { let o = Command::new("curl").args(["-fsSLI", "--connect-timeout", "8", "--max-time", "20", "-A", "astra-update", url]).stdin(Stdio::null()).output(); o.is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).to_lowercase().lines().filter_map(|l| l.strip_prefix("content-length:")?.trim().parse::<u64>().ok()).next_back() == Some(size)) }
/// From one place after the other, going on where it stopped. One that has not the file, or is slow, is left for the next.
fn bring(w: &What, to: &Path, gone: Duration, tell: &mut dyn FnMut(u64)) -> Res<()> {
    let mut from = w.from.clone(); let mut last = (size(to), Instant::now()); let mut wait = 1;
    loop {
        let n = size(to); tell(n); if n == w.size { return Ok(()); } if n > w.size { let _ = std::fs::remove_file(to); } let more = from.len() > 1; let url = format!("{}/{}", from[0].trim_end_matches('/'), w.file); if more && !there(&url, w.size) { from.remove(0); continue; }
        let mut c = Command::new("curl").args(["-fsSL", "--connect-timeout", "10", "--speed-time", if more { "15" } else { "30" }, "--speed-limit", if more { "60000" } else { "1" }, "-C", "-", "-A", "astra-update", "-o"]).arg(to).arg(&url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("curl: {e}"))?;
        let code = loop { if let Ok(Some(s)) = c.try_wait() { break s.code(); } let n = size(to); if n != last.0 { last = (n, Instant::now()); wait = 1; } tell(n); std::thread::sleep(Duration::from_millis(300)); }; if size(to) == w.size { continue; }
        // (it does not go on in the middle: from the front)
        if matches!(code, Some(33 | 36)) { let _ = std::fs::remove_file(to); } if more { from.remove(0); continue; }
        if last.1.elapsed() > gone { return Err(word(1, "")); } std::thread::sleep(Duration::from_secs(wait)); wait = (wait * 2).min(20); if code == Some(22) && from[0] != w.from[0] { from = w.from.clone(); }
    }
}
fn sum(p: &Path, tell: &mut dyn FnMut(u64)) -> Res<String> { use sha2::Digest; let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?; let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 4 << 20]; let mut all = 0; loop { let n = f.read(&mut b).map_err(|e| e.to_string())?; if n == 0 { break; } h.update(&b[..n]); all += n as u64; tell(all); } Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()) }
/// A file of the image, by the short names that every such image has: BOOT/ASTRA/VMLINUZ.
fn inside(f: &mut (impl Read + Seek), path: &str) -> Res<Vec<u8>> {
    let mut at = |lba: u64, n: usize| -> Res<Vec<u8>> { f.seek(SeekFrom::Start(lba * 2048)).map_err(|e| e.to_string())?; let mut b = vec![0u8; n]; f.read_exact(&mut b).map_err(|e| e.to_string())?; Ok(b) }; let le = |b: &[u8]| u32::from_le_bytes(b[..4].try_into().unwrap()) as u64;
    let d = at(16, 2048)?; if &d[1..6] != b"CD001" { return Err("this is not an image".into()); } let mut now = (le(&d[158..]), le(&d[166..]), true);
    for part in path.split('/') {
        if !now.2 || now.1 > 16 << 20 { return Err(format!("{path} is not in the image")); } let b = at(now.0, now.1 as usize)?; let mut i = 0; let mut found = None;
        while i < b.len() { let n = b[i] as usize; if n == 0 { i = (i / 2048 + 1) * 2048; continue; } if i + n > b.len() || n < 34 { break; } let e = &b[i..i + n]; let l = e[32] as usize; let name = String::from_utf8_lossy(&e[33..(33 + l).min(n)]).to_string(); let name = name.split(';').next().unwrap_or("").trim_end_matches('.'); if name.eq_ignore_ascii_case(part) { found = Some((le(&e[2..]), le(&e[10..]), e[25] & 2 != 0)); break; } i += n; }
        now = found.ok_or_else(|| format!("{path} is not in the image"))?;
    }
    if now.2 || now.1 > 1 << 30 { return Err(format!("{path} is not a file")); } at(now.0, now.1 as usize)
}

// ------------------------------------------------------------------ where it starts from

fn parts(fstab: &str) -> (Option<String>, Option<String>) { let g = |at: &str| fstab.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|f| f.len() > 2 && f[1] == at).and_then(|f| f[0].strip_prefix("PARTUUID=")).map(|i| i.trim_matches('"').to_lowercase()); (g("/"), g("/boot/efi")) }
/// The device of a partition, by its number.
fn device(id: &str) -> Option<String> {
    for e in std::fs::read_dir("/sys/block").ok()?.flatten() { let n = e.file_name().to_string_lossy().to_string(); if ["loop", "ram", "zram", "sr", "fd", "dm-", "md"].iter().any(|p| n.starts_with(p)) { continue; } let ss = text(format!("/sys/block/{n}/queue/logical_block_size")).trim().parse().unwrap_or(512); let Ok(f) = std::fs::File::open(format!("/dev/{n}")) else { continue }; if let Some(p) = disks::table(&f, ss).parts.iter().find(|p| p.uuid.eq_ignore_ascii_case(id)) { return Some(format!("/dev/{n}{}{}", if n.ends_with(|c: char| c.is_ascii_digit()) { "p" } else { "" }, p.num)); } } None
}
fn put(p: &Path, b: &[u8]) -> Res<()> { let e = |e: std::io::Error| word(3, &e.to_string()); if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(e)?; } let mut f = std::fs::File::create(p).map_err(e)?; f.write_all(b).map_err(e)?; f.sync_all().map_err(e)?; drop(f); if std::fs::read(p).map_err(e)? == b { Ok(()) } else { Err(word(3, "it reads back otherwise")) } }
/// What was started before, as a second choice.
fn other(conf: &str) -> String { let Some(i) = conf.find("\n/") else { return String::new() }; let e = &conf[i + 1..]; let e = e[1..].find("\n/").map_or(e, |j| &e[..j + 2]); let (_, rest) = e.split_once('\n').unwrap_or((e, "")); format!("\n/astraOS (previous version)\n{rest}") }
/// The kernel and its first system beside what is there; the boot loader is told last. It keeps what it knew in before.conf.
fn start(at: &Path, id: &str, look: &str, kernel: &[u8], initrd: &[u8]) -> Res<()> {
    let (c, b) = (at.join("boot/limine/limine.conf"), at.join("boot/limine/before.conf")); let was = std::fs::read(&c).map_err(|e| word(3, &e.to_string()))?; if !was.windows(11).any(|w| w == b"/boot/astra") { put(&b, &was)?; } put(&at.join("boot/astra/vmlinuz"), kernel)?; put(&at.join("boot/astra/initrd.img"), initrd)?;
    let before = String::from_utf8_lossy(&std::fs::read(&b).unwrap_or_default()).into_owned(); let t = look.replace("@ROOT@", id) + &other(&before); for p in ["EFI/BOOT/limine.conf", "boot/limine/limine.conf"] { put(&at.join(p), t.as_bytes())?; } Ok(())
}

fn go() -> Res<()> {
    let w = what(&text(WHAT))?; let no = |s: &str| word(4, s); let (root, esp) = parts(&text("/etc/fstab")); let (root, esp) = (root.ok_or(no("/etc/fstab"))?, esp.ok_or(no("/boot/efi"))?); let dev = device(&esp).ok_or(no("ESP"))?;
    // (an encrypted one is on a device of its own, and Linux would not find it by this number)
    let rd = device(&root).ok_or(no("root"))?; let on = std::fs::metadata("/").map_or(0, |m| m.dev()); if std::fs::metadata(&rd).is_ok_and(|m| m.rdev() != on && on != 0 && Path::new("/dev/mapper").read_dir().is_ok_and(|d| d.count() > 1)) { return Err(no("LUKS")); }
    std::fs::create_dir_all(NEXT).map_err(|e| e.to_string())?; let part = PathBuf::from(format!("{NEXT}/{}.part", w.file)); for f in std::fs::read_dir(NEXT).into_iter().flatten().flatten() { if f.path() != part { let _ = std::fs::remove_file(f.path()); } }
    let need = w.size.saturating_sub(size(&part)) + w.room + w.room / 10 + (1 << 30); if free("/") < need { let _ = std::fs::remove_dir_all(NEXT); return Err(word(0, &gb(need + size(&part)))); }
    let all = w.size as f64; bring(&w, &part, Duration::from_secs(180), &mut |n| step(75.0 + 21.0 * n as f64 / all))?; let mut last = 0; if sum(&part, &mut |n| if n - last > 64 << 20 { last = n; step(96.0 + 2.0 * n as f64 / all) })? != w.sum { let _ = std::fs::remove_file(&part); return Err(word(2, "")); }
    step(98.2); let (k, i) = { let mut f = std::fs::File::open(&part).map_err(|e| e.to_string())?; (inside(&mut f, "BOOT/ASTRA/VMLINUZ")?, inside(&mut f, "BOOT/ASTRA/INITRD.IMG")?) }; let look = text(LOOK); if look.is_empty() { return Err("the bundle is not whole".into()); }
    let _ = std::fs::create_dir_all(ESP); let m = |p: &str, a: &[&str]| Command::new(p).args(a).stdin(Stdio::null()).output().map_err(|e| e.to_string()).and_then(|o| if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }); m("mount", &["-t", "vfat", &dev, ESP]).map_err(|e| word(3, &e))?;
    let r = start(Path::new(ESP), &root, &look, &k, &i).and_then(|_| std::fs::rename(&part, format!("{NEXT}/{}", w.file)).map_err(|e| e.to_string())); if r.is_err() { if let Ok(b) = std::fs::read(format!("{ESP}/boot/limine/before.conf")) { for p in ["EFI/BOOT/limine.conf", "boot/limine/limine.conf"] { let _ = put(&Path::new(ESP).join(p), &b); } } } unsafe { libc::sync(); } let _ = m("umount", &[ESP]); r?;
    step(99.0); println!("astraOS {} is on the disk: it is set up with the next start.", w.version); Ok(())
}
fn main() {
    if let Err(e) = go() { eprintln!("{e}"); let _ = std::io::stderr().flush(); let who: i32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or_else(|| unsafe { libc::getppid() }); if who > 1 { unsafe { libc::kill(who, libc::SIGKILL); } } std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn what_the_bundle_says() { let t = format!("version=27.1\nfile=astraOS-27.1.iso\nsize=7\nsum={}\nroom=9\nfrom=https://a/x\nfrom=https://b\n", "0".repeat(64)); let w = what(&t).unwrap(); assert_eq!((w.version.as_str(), w.size, w.room, w.from.len()), ("27.1", 7, 9, 2)); assert!(what("version=1\n").is_err()); }
    #[test] fn numbers_of_partitions() { assert_eq!(parts("PARTUUID=AA-1 / ext4 defaults 0 1\nPARTUUID=bb /boot/efi vfat noauto 0 2\n"), (Some("aa-1".into()), Some("bb".into()))); assert_eq!(parts("/dev/x / ext4\n").0, None); }
    /// A disc with a folder in it, and a file in that.
    #[test] fn a_file_in_an_image() {
        let mut d = vec![0u8; 2048 * 24]; let rec = |lba: u32, size: u32, dir: bool, name: &[u8]| { let mut e = vec![0u8; 33 + name.len() + (name.len() + 1) % 2]; e[0] = e.len() as u8; e[2..6].copy_from_slice(&lba.to_le_bytes()); e[10..14].copy_from_slice(&size.to_le_bytes()); e[25] = if dir { 2 } else { 0 }; e[32] = name.len() as u8; e[33..33 + name.len()].copy_from_slice(name); e };
        d[16 * 2048 + 1..16 * 2048 + 6].copy_from_slice(b"CD001"); let r = rec(18, 2048, true, &[0]); d[16 * 2048 + 156..16 * 2048 + 156 + r.len()].copy_from_slice(&r); let mut at = 18 * 2048; for e in [rec(18, 2048, true, &[0]), rec(18, 2048, true, &[1]), rec(19, 2048, true, b"BOOT")] { d[at..at + e.len()].copy_from_slice(&e); at += e.len(); } let e = rec(20, 5, false, b"VMLINUZ.;1"); d[19 * 2048..19 * 2048 + e.len()].copy_from_slice(&e); d[20 * 2048..20 * 2048 + 5].copy_from_slice(b"linux");
        let mut c = std::io::Cursor::new(d); assert_eq!(inside(&mut c, "BOOT/VMLINUZ").unwrap(), b"linux"); assert!(inside(&mut c, "BOOT/INITRD.IMG").is_err() && inside(&mut c, "BOOT").is_err());
    }
    #[test] fn the_boot_loader_is_told_and_remembers() { let d = std::env::temp_dir().join(format!("astra-esp-{}", std::process::id())); std::fs::create_dir_all(d.join("boot/limine")).unwrap(); std::fs::write(d.join("boot/limine/limine.conf"), "timeout: 0\n\n/astraOS\n    protocol: limine\n    path: boot():/boot/freetnu\n\n/astraOS (previous kernel)\n    path: boot():/boot/freetnu.old\n").unwrap(); for _ in 0..2 { start(&d, "ab", "/astraOS\n path: boot():/boot/astra/vmlinuz\n cmdline: root=PARTUUID=@ROOT@\n", b"k", b"i").unwrap(); } assert!(text(d.join("boot/limine/before.conf")).starts_with("timeout: 0\n")); assert!(text(d.join("EFI/BOOT/limine.conf")).contains("\n/astraOS (previous version)\n    protocol: limine\n    path: boot():/boot/freetnu\n") && !text(d.join("EFI/BOOT/limine.conf")).contains("freetnu.old")); assert!(text(d.join("EFI/BOOT/limine.conf")).contains("PARTUUID=ab") && text(d.join("boot/limine/limine.conf")).contains("PARTUUID=ab")); let _ = std::fs::remove_dir_all(d); }
}
