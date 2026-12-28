//! A whole tree of files somewhere else, as it is: owners, rights, times, links
//! of both kinds, devices, and what is written beside files (their capabilities).
use std::collections::HashMap;
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use crate::c;

/// How many bytes the files below have.
pub fn size(p: &Path) -> u64 { let mut n = 0; for f in fs::read_dir(p).into_iter().flatten().flatten() { let Ok(m) = f.metadata() else { continue }; n += if m.is_dir() { 4096 + size(&f.path()) } else if m.is_file() { m.len() } else { 512 }; } n }
fn at(e: io::Error, p: &Path) -> io::Error { io::Error::new(e.kind(), format!("{}: {e}", p.display())) }
fn done(r: libc::c_int) -> io::Result<()> { if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) } }
fn beside(from: &Path, to: &Path) {
    let (f, t) = (c(&from.to_string_lossy()), c(&to.to_string_lossy())); let mut b = [0u8; 4096]; let n = unsafe { libc::llistxattr(f.as_ptr(), b.as_mut_ptr() as _, b.len()) }; if n <= 0 { return; }
    for k in b[..n as usize].split(|x| *x == 0).filter(|k| !k.is_empty()) { let k = c(&String::from_utf8_lossy(k)); let mut v = [0u8; 65536]; let n = unsafe { libc::lgetxattr(f.as_ptr(), k.as_ptr(), v.as_mut_ptr() as _, v.len()) }; if n >= 0 { unsafe { libc::lsetxattr(t.as_ptr(), k.as_ptr(), v.as_ptr() as _, n as usize, 0); } } }
}
/// The outside of a file: whose it is, what may be done with it, when it was made.
fn clothe(from: &Path, to: &Path, m: &fs::Metadata) -> io::Result<()> {
    let t = c(&to.to_string_lossy()); unsafe { done(libc::lchown(t.as_ptr(), m.uid(), m.gid()))?; if !m.file_type().is_symlink() { done(libc::chmod(t.as_ptr(), m.mode() & 0o7777))?; } } beside(from, to);
    let s = libc::timespec { tv_sec: m.mtime() as _, tv_nsec: m.mtime_nsec() as _ }; unsafe { libc::utimensat(libc::AT_FDCWD, t.as_ptr(), [s, s].as_ptr(), libc::AT_SYMLINK_NOFOLLOW); } Ok(())
}
pub struct Copy<'a> { pub tell: &'a mut dyn FnMut(u64), /// not these, by their way from the top
    pub not: &'a dyn Fn(&Path) -> bool, links: HashMap<(u64, u64), PathBuf>, n: u64 }
impl<'a> Copy<'a> {
    pub fn new(tell: &'a mut dyn FnMut(u64), not: &'a dyn Fn(&Path) -> bool) -> Copy<'a> { Copy { tell, not, links: HashMap::new(), n: 0 } }
    /// What is in the folder `from` into the folder `to`.
    pub fn all(&mut self, from: &Path, to: &Path) -> io::Result<()> { self.dir(from, to, Path::new("")) }
    fn dir(&mut self, from: &Path, to: &Path, rel: &Path) -> io::Result<()> {
        let m = from.symlink_metadata().map_err(|e| at(e, from))?; if !to.is_dir() { fs::create_dir_all(to).map_err(|e| at(e, to))?; } let mut l: Vec<_> = fs::read_dir(from).map_err(|e| at(e, from))?.flatten().collect(); l.sort_by_key(|f| f.file_name());
        for f in l { let r = rel.join(f.file_name()); if (self.not)(&r) { continue; } let (a, b) = (f.path(), to.join(f.file_name())); let m = f.metadata().map_err(|e| at(e, &a))?; if m.is_dir() { self.dir(&a, &b, &r)?; self.n += 4096; } else { self.one(&a, &b, &m).map_err(|e| at(e, &b))?; } }
        clothe(from, to, &m).map_err(|e| at(e, to))
    }
    fn one(&mut self, a: &Path, b: &Path, m: &fs::Metadata) -> io::Result<()> {
        if b.symlink_metadata().is_ok() { if b.is_dir() && !b.is_symlink() { fs::remove_dir_all(b)?; } else { fs::remove_file(b)?; } }
        if m.nlink() > 1 { if let Some(p) = self.links.get(&(m.dev(), m.ino())) { return fs::hard_link(p, b); } self.links.insert((m.dev(), m.ino()), b.into()); }
        let t = m.file_type(); if t.is_symlink() { std::os::unix::fs::symlink(fs::read_link(a)?, b)?; } else if t.is_file() { let mut i = fs::File::open(a)?; let mut o = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(b)?; let n = io::copy(&mut i, &mut o)?; if n != m.len() { return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "not whole")); } self.n += n; } else { let p = c(&b.to_string_lossy()); done(unsafe { libc::mknod(p.as_ptr(), m.mode() as _, m.rdev() as _) })?; }
        if !t.is_file() { self.n += 512; } clothe(a, b, m)?; (self.tell)(self.n); Ok(())
    }
}

#[test] fn as_it_is() {
    let d = std::env::temp_dir().join(format!("astra-tree-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let (a, b) = (d.join("a"), d.join("b")); fs::create_dir_all(a.join("x/y")).unwrap(); fs::create_dir_all(a.join("no")).unwrap(); fs::write(a.join("x/y/f"), "hello").unwrap(); fs::hard_link(a.join("x/y/f"), a.join("x/g")).unwrap(); std::os::unix::fs::symlink("y/f", a.join("x/l")).unwrap(); fs::write(a.join("no/n"), "").unwrap();
    use std::os::unix::fs::PermissionsExt; fs::set_permissions(a.join("x/y/f"), fs::Permissions::from_mode(0o751)).unwrap(); let mut n = 0; let not = |p: &Path| p == Path::new("no"); Copy::new(&mut |k| n = k, &not).all(&a, &b).unwrap();
    assert_eq!(fs::read(b.join("x/g")).unwrap(), b"hello"); assert_eq!(b.join("x/g").metadata().unwrap().ino(), b.join("x/y/f").metadata().unwrap().ino()); assert_eq!(fs::read_link(b.join("x/l")).unwrap(), Path::new("y/f")); assert_eq!(b.join("x/y/f").metadata().unwrap().mode() & 0o7777, 0o751); assert_eq!(a.join("x/y/f").metadata().unwrap().mtime(), b.join("x/y/f").metadata().unwrap().mtime()); assert!(!b.join("no").exists() && n > 5);
    Copy::new(&mut |_| {}, &not).all(&a, &b).unwrap(); let _ = fs::remove_dir_all(&d);
}
