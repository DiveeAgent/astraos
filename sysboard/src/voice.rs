//! Words from speech, and speech from words, both on this computer.
use crate::brain::Shared;
use crate::lang::t;
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// Write down what was said (16 kHz, one channel), and in which language. With
/// `any` that may be another than `lang`.
pub fn words(pcm: &[i16], lang: &str, any: bool) -> Result<(String, String), String> {
    let m = crate::models::ear(); if !m.exists() { return Err(t("Speech recognition requires an additional download, available in Settings > Miria.")); } let d = std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or("/tmp".into())).join("miria.wav"); let n = pcm.len() as u32 * 2; let mut b = Vec::with_capacity(44 + n as usize); b.extend(b"RIFF"); b.extend((36 + n).to_le_bytes()); b.extend(b"WAVEfmt "); b.extend(16u32.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(1u16.to_le_bytes()); b.extend(16000u32.to_le_bytes()); b.extend(32000u32.to_le_bytes()); b.extend(2u16.to_le_bytes()); b.extend(16u16.to_le_bytes()); b.extend(b"data"); b.extend(n.to_le_bytes()); for v in pcm { b.extend(v.to_le_bytes()); }
    std::fs::write(&d, b).map_err(|e| e.to_string())?; let r = write_down(&m, &d, lang, any); let _ = std::fs::remove_file(&d); r
}
fn write_down(m: &std::path::Path, wav: &std::path::Path, lang: &str, any: bool) -> Result<(String, String), String> {
    let one = |l: &str| -> Result<(String, String), String> { match Command::new(crate::models::engine("whisper-cli")).args(["-m", &m.display().to_string(), "-f", &wav.display().to_string(), "-l", l, "-nt"]).stdin(Stdio::null()).output() { Ok(o) if o.status.success() => { let s = String::from_utf8_lossy(&o.stdout).trim().replace('\n', " "); Ok((if s.starts_with(['[', '(', '*']) { String::new() } else { s }, String::from_utf8_lossy(&o.stderr).into_owned())) } _ => Err(t("Sorry, I didn't understand that.")) } };
    if any { let (s, log) = one("auto")?; if let Some((l, p)) = crate::talk::heard(&log) { if crate::talk::sure(&l, p, lang, &s) { return Ok((s, l)); } } } one(lang).map(|r| (r.0, lang.into()))
}
/// Say it, unless something newer has begun. The voice writes sound, sentence
/// by sentence, and the player takes it as it comes.
pub fn say(s: &str, lang: &str, sh: &Mutex<Shared>, run: u32) {
    let Some(v) = crate::models::voice(lang) else { return }; crate::models::mend(&v); let m = crate::models::mouth(); let home = m.parent().unwrap().to_path_buf();
    let Ok(mut c) = Command::new("/usr/bin/glibc-run").arg(&m).args(["--model", &v.display().to_string(), "--output-raw", "--sentence_silence", "0.18", "--quiet"]).env("LD_LIBRARY_PATH", &home).current_dir(&home).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return };
    let out = c.stdout.take().unwrap(); let Ok(mut p) = Command::new("pw-play").args(["--rate", "22050", "--channels", "1", "--format", "s16", "-"]).stdin(out).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { let _ = c.kill(); let _ = c.wait(); return };
    { let mut g = sh.lock().unwrap(); if g.run != run { let _ = p.kill(); } else { g.pid = p.id(); } } if let Some(mut i) = c.stdin.take() { let _ = i.write_all(spoken(s).as_bytes()); }
    let _ = p.wait(); if let Ok(Some(e)) = c.try_wait() { if !e.success() { crate::log(&format!("miria: the voice for {lang} ended: {e}")); } } let _ = c.kill(); let _ = c.wait(); let mut g = sh.lock().unwrap(); if g.pid == p.id() { g.pid = 0; }
}
/// How it is read: one line, without signs nobody says and without addresses.
fn spoken(s: &str) -> String { let mut o = String::new(); for w in s.split_whitespace() { if w.starts_with("http") { continue; } o.push_str(&w.replace(['*', '_', '#', '`', '\u{201c}', '\u{201d}'], "").replace("°C", "°")); o.push(' '); } o.trim().to_string() + "\n" }
