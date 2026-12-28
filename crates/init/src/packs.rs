//! The programs of Debian that lay out packages, started so that we hear how
//! far they are. What they and the scripts of the packages say is kept in a log.
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

pub const LOG: &str = "/var/log/astra/packages.log";
/// `p` with `a`; each line about how far it is goes to `tell` (with -o APT::Status-Fd=3).
/// apt keeps the place where it says that from the programs it starts. It must not be their
/// standard output: a script that cannot write one line fails, and with it the package.
pub fn run(p: &str, a: &[&str], tell: &mut dyn FnMut(&str)) -> Result<(), String> { run_to(LOG, p, a, tell) }
fn run_to(log: &str, p: &str, a: &[&str], tell: &mut dyn FnMut(&str)) -> Result<(), String> {
    let open = |fresh: bool| std::fs::File::options().create(true).write(true).append(!fresh).truncate(fresh).open(log); if let Some(d) = std::path::Path::new(log).parent() { let _ = std::fs::create_dir_all(d); } let mut f = open(std::fs::metadata(log).is_ok_and(|m| m.len() > 4 << 20)).ok(); if let Some(f) = &mut f { let _ = writeln!(f, "\n== {} {p} {}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()), a.join(" ")); }
    let mut c = Command::new("/bin/sh").args(["-c", "exec 3>&1 >>\"$0\"; exec \"$@\"", if f.is_some() { log } else { "/dev/null" }, p]).args(a).env("LC_ALL", "C.UTF-8").env("DEBIAN_FRONTEND", "noninteractive").env("DEBCONF_NONINTERACTIVE_SEEN", "true").env("PATH", "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin").env("HOME", "/root").env("TERM", "dumb").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("{p}: {e}"))?;
    // (whatever letters they use: who stops reading here stops them there)
    fn lines(r: impl std::io::Read, mut with: impl FnMut(&str)) { let mut r = BufReader::new(r); let mut b = vec![]; while r.read_until(b'\n', &mut b).is_ok_and(|n| n > 0) { with(String::from_utf8_lossy(&b).trim_end()); b.clear(); } }
    let er = c.stderr.take().unwrap(); let t = std::thread::spawn(move || { let mut last = String::new(); lines(er, |l| { if let Some(f) = &mut f { let _ = writeln!(f, "{l}"); } if l.starts_with("E: ") || l.contains("rror") && !last.starts_with("E: ") { last = l.to_string(); } }); last });
    lines(c.stdout.take().unwrap(), tell); let ok = c.wait().is_ok_and(|s| s.success()); let e = t.join().unwrap_or_default(); if ok { Ok(()) } else { Err(if e.is_empty() { format!("{p} did not work") } else { e }) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A script says something, as those of packages do, while apt keeps its own line to us.
    #[test] fn what_scripts_say_does_not_stop_them() {
        let log = std::env::temp_dir().join(format!("astra-packs-{}", std::process::id())); let _ = std::fs::remove_file(&log); let log = log.to_str().unwrap(); let mut got = vec![];
        run_to(log, "/bin/sh", &["-c", "echo pmstatus:a:50.0:x >&3; printf 'pmstatus:\\377:70.0:y\\n' >&3; exec 3>&-; echo said || exit 9; printf '\\377odd\\n' >&2; echo after"], &mut |l| got.push(l.to_string())).unwrap(); assert_eq!(got.len(), 2); assert_eq!(got[0], "pmstatus:a:50.0:x"); let t = String::from_utf8_lossy(&std::fs::read(log).unwrap()).into_owned(); assert!(t.contains("said") && t.contains("after") && t.contains("odd"), "{t}");
        assert_eq!(run_to(log, "/bin/sh", &["-c", "echo 'E: no' >&2; echo an error more >&2; exit 100"], &mut |_| {}), Err("E: no".into())); let _ = std::fs::remove_file(log);
    }
}
