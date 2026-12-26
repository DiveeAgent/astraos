//! What Miria is made of: her mind, which comes in three sizes, her ear and
//! her voice. All of it is fetched when it is wanted and stays on this computer.
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, Debug)]
pub struct Model { pub id: &'static str, pub about: &'static str, pub size: f64, pub ram: f32 }
pub const LIGHT: Model = Model { id: "light", about: "Fast. For simple questions and commands, on any computer.", size: 1.28e9, ram: 4.0 };
pub const MEDIUM: Model = Model { id: "medium", about: "Balanced. Good understanding with fast responses.", size: 2.74e9, ram: 8.0 };
pub const EXTRA: Model = Model { id: "extra", about: "Most capable. For longer texts and complex questions.", size: 5.68e9, ram: 16.0 };
pub const ALL: [Model; 3] = [LIGHT, MEDIUM, EXTRA];
impl Model { pub fn best(&self, ram: f32) -> &'static str { if ram > 15.0 { "medium" } else { "light" } } }

/// A file as it has to be: what is not exactly this is thrown away.
struct File { name: &'static str, url: &'static str, size: u64, sha: &'static str }
macro_rules! f { ($n:expr, $u:expr, $s:expr, $h:expr) => { File { name: $n, url: $u, size: $s, sha: $h } } }
macro_rules! hf { ($r:expr) => { concat!("https://huggingface.co/", $r) } }
macro_rules! say { ($r:expr) => { concat!("https://huggingface.co/rhasspy/piper-voices/resolve/6f75de497640247e030d7607ac2a5fe335b6f8e9/", $r) } }
// Qwen 3.5 (Apache 2.0), made small by Unsloth
const MINDS: [File; 3] = [
    f!("miria-light.gguf", hf!("unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf"), 1280835840, "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223"),
    f!("miria-medium.gguf", hf!("unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf"), 2740937888, "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4"),
    f!("miria-extra.gguf", hf!("unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf"), 5680522464, "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8"),
];
// Whisper (MIT)
const EAR: File = f!("miria-ear.bin", hf!("ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-small-q5_1.bin"), 190085487, "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb");
// Piper (MIT) with eSpeak NG (GPL-3.0), a program of its own
const MOUTH: File = f!("voice.tar.gz", "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_linux_x86_64.tar.gz", 26460462, "a50cb45f355b7af1f6d758c1b360717877ba0a398cc8cbe6d2a7a3a26e225992");
// The voices: all free to use (public domain, CC0; the French one CC BY 4.0, SIWIS)
const VOICES: [(&str, File, File); 6] = [
    ("en", f!("voice-en.onnx", say!("en/en_US/ljspeech/medium/en_US-ljspeech-medium.onnx"), 63531379, "6f52a751e2349abe7a76735eb09dc1875298c77ea2342ffd2fef79ff81b87f22"), f!("voice-en.onnx.json", say!("en/en_US/ljspeech/medium/en_US-ljspeech-medium.onnx.json"), 4972, "141d612cc0a95ed7efc1ca936b845c2364967f2e9217c5dbfcf69fc4d6c65860")),
    ("it", f!("voice-it.onnx", say!("it/it_IT/paola/medium/it_IT-paola-medium.onnx"), 63221984, "f9b8658aa8c01f8280aa88488f6e7643a639b6225a81514c40440a01f6364a20"), f!("voice-it.onnx.json", say!("it/it_IT/paola/medium/it_IT-paola-medium.onnx.json"), 6114, "10e46e8534dd2d4051f1534ba6542f189f854454acea44a6d45ff464a83260fa")),
    ("es", f!("voice-es.onnx", say!("es/es_ES/davefx/medium/es_ES-davefx-medium.onnx"), 63221984, "d2c9224e122321aac3c33343957fff4d0f465226cb74c66b0f520ca3f8c0dd07"), f!("voice-es.onnx.json", say!("es/es_ES/davefx/medium/es_ES-davefx-medium.onnx.json"), 6175, "7d82d069eccca0f87963bd23c33166fe1ef6d24a6b231543931bfe692397f256")),
    ("fr", f!("voice-fr.onnx", say!("fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx"), 63221984, "b1d946fd68d0347155fa59bce0a018924abbef3c1561181db45ca463d83963ef"), f!("voice-fr.onnx.json", say!("fr/fr_FR/siwis/medium/fr_FR-siwis-medium.onnx.json"), 6369, "3b3efdbcdcae930c40d8255527170ec5c87bf05e510b67f53d75fd028df40f43")),
    ("de", f!("voice-de.onnx", say!("de/de_DE/thorsten/medium/de_DE-thorsten-medium.onnx"), 63221984, "fd270eb3d1ebf91d763f8a0f949b1b1bebdfefaea18c3aaf8577dd34536e064f"), f!("voice-de.onnx.json", say!("de/de_DE/thorsten/medium/de_DE-thorsten-medium.onnx.json"), 6455, "e5bb7410dcbbcc0be6f4544f6bc66612b315ab5cb3099ec44bb46d860bc7cca9")),
    ("pt", f!("voice-pt.onnx", say!("pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx"), 63221984, "75e913eb463db0b6ac7ddf68d3e4c9ac19ace36dc3b710a81039b448352b8ffc"), f!("voice-pt.onnx.json", say!("pt/pt_BR/faber/medium/pt_BR-faber-medium.onnx.json"), 6257, "6b6801319e5a70aa4d75c63343515f55d1cd671ecd1ac511586bc16216812261")),
];

pub fn dir() -> PathBuf { crate::conf::home().join(".local/share/astra/models") }
fn voice_of(lang: &str) -> &'static (&'static str, File, File) { VOICES.iter().find(|v| lang.starts_with(v.0)).unwrap_or(&VOICES[0]) }
/// What belongs to a part: "light", "medium", "extra", "ear" or "voice".
fn files(id: &str, lang: &str) -> Vec<&'static File> {
    static E: File = EAR; static M: File = MOUTH; static T: [File; 3] = MINDS; static V: [(&str, File, File); 6] = VOICES;
    match id { "light" => vec![&T[0]], "medium" => vec![&T[1]], "extra" => vec![&T[2]], "ear" => vec![&E], "voice" => { let v = &V[VOICES.iter().position(|v| v.0 == voice_of(lang).0).unwrap()]; vec![&M, &v.1, &v.2] } _ => vec![] }
}
/// (the archive of the voice is not kept: what was in it is)
fn here(f: &File) -> bool { if f.name.ends_with(".gz") { mouth().is_file() } else { dir().join(f.name).is_file() } }
pub fn mouth() -> PathBuf { dir().join("piper/piper") }
pub fn ear() -> PathBuf { dir().join(EAR.name) }
/// The voice for this language, if it is here.
pub fn voice(lang: &str) -> Option<PathBuf> { there("voice", lang).then(|| dir().join(voice_of(lang).1.name)) }
pub fn there(id: &str, lang: &str) -> bool { let f = files(id, lang); !f.is_empty() && f.into_iter().all(here) }
/// The chosen mind, or another that is here.
pub fn usable(want: &str) -> Option<PathBuf> { [want, "medium", "light", "extra"].into_iter().find(|i| ALL.iter().any(|m| m.id == *i) && there(i, "")).map(|i| dir().join(format!("miria-{i}.gguf"))) }
/// Her programs, in the make that is quickest on this processor.
pub fn engine(name: &str) -> PathBuf {
    if let Some(d) = std::env::var_os("ASTRA_ENGINE") { return PathBuf::from(d).join(name); }
    #[cfg(target_arch = "x86_64")]
    let l = if is_x86_feature_detected!("avx512f") && is_x86_feature_detected!("avx512bw") && is_x86_feature_detected!("avx512dq") && is_x86_feature_detected!("avx512vl") && is_x86_feature_detected!("avx512cd") && is_x86_feature_detected!("avx512vbmi") && is_x86_feature_detected!("avx512vnni") { "v4" } else if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("f16c") && is_x86_feature_detected!("bmi2") { "v3" } else { "v2" };
    #[cfg(not(target_arch = "x86_64"))]
    let l = "v2";
    Path::new("/System/Core/miria").join(l).join(name)
}

/// How far each part is; below zero: -1 it did not arrive, -2 there is no room.
static AT: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);
static STOP: Mutex<Option<HashSet<String>>> = Mutex::new(None);
fn note(id: &str, v: Option<f32>) { let mut g = AT.lock().unwrap(); let m = g.get_or_insert_with(HashMap::new); match v { Some(v) => { m.insert(id.into(), v); } None => { m.remove(id); } } drop(g); crate::wake(); }
pub fn at(id: &str) -> Option<f32> { AT.lock().unwrap().as_ref().and_then(|m| m.get(id).copied()) }
fn stopped(id: &str) -> bool { STOP.lock().unwrap().as_ref().is_some_and(|s| s.contains(id)) }
pub fn state(lang: &str, ram: f32) -> Value {
    let mut o = serde_json::Map::new(); for m in ALL { o.insert(m.id.into(), json!({ "size": m.size, "there": there(m.id, lang), "at": at(m.id), "about": m.about, "fits": ram + 0.6 >= m.ram, "best": m.best(ram) == m.id })); }
    for id in ["ear", "voice"] { o.insert(id.into(), json!({ "size": files(id, lang).iter().map(|f| f.size).sum::<u64>(), "there": there(id, lang), "at": at(id) })); } o.into()
}
pub fn drop_it(id: &str, lang: &str) { stop(id); for f in files(id, lang) { let _ = std::fs::remove_file(dir().join(f.name)); let _ = std::fs::remove_file(part(f)); } if id == "voice" { let _ = std::fs::remove_dir_all(dir().join("piper")); } crate::brain::rest(); }
/// No longer wanted while it is on its way.
pub fn stop(id: &str) { if at(id).is_some_and(|a| a >= 0.0) { STOP.lock().unwrap().get_or_insert_with(HashSet::new).insert(id.into()); } else { note(id, None); } }
fn part(f: &File) -> PathBuf { dir().join(format!("{}.part", f.name)) }
fn long(p: &Path) -> u64 { std::fs::metadata(p).map_or(0, |d| d.len()) }
fn room() -> u64 { use std::os::unix::ffi::OsStrExt; let Ok(c) = std::ffi::CString::new(dir().as_os_str().as_bytes()) else { return u64::MAX }; let mut s: libc::statvfs = unsafe { std::mem::zeroed() }; if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 { return u64::MAX; } s.f_bavail as u64 * s.f_frsize as u64 }

/// Brings a part here. What a stop has left is gone on with.
pub fn get(id: &str, lang: &str) {
    let l = files(id, lang); if l.is_empty() || there(id, lang) || at(id).is_some_and(|a| a >= 0.0) { return; }
    if let Some(s) = STOP.lock().unwrap().as_mut() { s.remove(id); } note(id, Some(0.0)); let id = id.to_string(); let gone = files(&id, lang);
    std::thread::spawn(move || {
        let _ = std::fs::create_dir_all(dir()); for f in &l { if !here(f) { let _ = std::fs::OpenOptions::new().create(true).append(true).open(part(f)); } } let all: u64 = l.iter().map(|f| f.size).sum(); let mut done = 0; let mut end = None;
        for f in l { if !here(f) { if let Err(e) = fetch(&id, f, done, all) { end = Some(e); break; } } done += f.size; } if end == Some(0.0) { for f in files(&id, "").into_iter().chain(gone) { let _ = std::fs::remove_file(part(f)); } }
        crate::log(&format!("miria {id}: {}", match end { None => "here", Some(0.0) => "stopped", Some(-2.0) => "no room", _ => "did not arrive" })); note(&id, end.filter(|e| *e < 0.0));
    });
}
fn fetch(id: &str, f: &File, before: u64, all: u64) -> Result<(), f32> {
    let p = part(f); let name = p.display().to_string(); if room() < f.size.saturating_sub(long(&p)) + (1 << 30) { return Err(-2.0); }
    for _ in 0..5 {
        if long(&p) < f.size {
            let mut c = std::process::Command::new("curl").args(["-fsSL", "--proto", "=https", "--connect-timeout", "20", "--speed-limit", "2000", "--speed-time", "45", "--retry", "8", "--retry-delay", "3", "-C", "-", "-o", &name, f.url]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|_| -1.0f32)?;
            let ok = loop {
                std::thread::sleep(Duration::from_millis(300)); note(id, Some((((before + long(&p)) as f64 / all as f64) as f32).min(0.995)));
                if stopped(id) { let _ = c.kill(); let _ = c.wait(); let _ = std::fs::remove_file(&p); return Err(0.0); } if let Ok(Some(s)) = c.try_wait() { break s.success(); }
            };
            if !ok { for _ in 0..12 { if stopped(id) { let _ = std::fs::remove_file(&p); return Err(0.0); } std::thread::sleep(Duration::from_millis(350)); } continue; }
        }
        if crate::host::run("sha256sum", &[&name]).split_whitespace().next() == Some(f.sha) {
            if !f.name.ends_with(".gz") { return std::fs::rename(&p, dir().join(f.name)).map_err(|_| -1.0); }
            let ok = crate::host::ok("tar", &["-xzf", &name, "-C", &dir().display().to_string()]); let _ = std::fs::remove_file(&p); return if ok && mouth().is_file() { Ok(()) } else { Err(-1.0) };
        }
        let _ = std::fs::remove_file(&p);
    }
    Err(-1.0)
}
/// What did not arrive is tried again now and then.
pub fn again(lang: &str) { for id in ["light", "medium", "extra", "ear", "voice"] { if at(id) == Some(-1.0) && files(id, lang).iter().any(|f| part(f).exists()) { get(id, lang); } } }
/// What was begun and not finished, or was asked for in the setup, goes on.
pub fn resume(lang: &str, on: bool, voice: bool) {
    let first = crate::conf::dir().join("first.json"); let mut want: Vec<String> = vec![]; if let Some(v) = std::fs::read(&first).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) { if let Some(m) = v["model"].as_str() { want.push(m.into()); } let _ = std::fs::remove_file(&first); }
    if !on { return; } for m in ALL { if files(m.id, lang).iter().any(|f| part(f).exists()) && !want.iter().any(|w| w == m.id) { want.push(m.id.into()); } }
    if !want.is_empty() || part(&EAR).exists() { want.push("ear".into()); if voice { want.push("voice".into()); } } for w in want { get(&w, lang); }
}
