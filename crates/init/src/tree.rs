//! A whole tree of files somewhere else, as it is: owners, rights, times, links
//! of both kinds, devices, and what is written beside files (their capabilities).
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
#[cfg(target_os = "linux")]
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use crate::c;
use crate::io_pressure::Pacer;
pub use crate::io_pressure::CopySpeed;

/// How many bytes the files below have.
pub fn size(p: &Path) -> u64 { let mut n = 0; for f in fs::read_dir(p).into_iter().flatten().flatten() { let Ok(m) = f.metadata() else { continue }; n += if m.is_dir() { 4096 + size(&f.path()) } else if m.is_file() { m.len() } else { 512 }; } n }
fn done(r: libc::c_int) -> io::Result<()> { if r == 0 { Ok(()) } else { Err(io::Error::last_os_error()) } }

const COPY_BUFFER: usize = 128 * 1024;
const SYNC_INTERVAL: u64 = 32 * 1024 * 1024;
const IO_RETRIES: u32 = 4;
const RETRY_DELAY_MS: u64 = 100;

fn io_at(e: io::Error, operation: &str, path: &Path) -> io::Error {
    io::Error::new(e.kind(), format!("{operation} {}: {e}", path.display()))
}

fn retryable(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)
        || e.raw_os_error() == Some(libc::EIO)
}

fn retry_wait(operation: &str, path: &Path, attempt: u32, e: &io::Error) {
    crate::say(&format!(
        "tree: {operation} {} failed; retry {}/{}: {e}",
        path.display(),
        attempt + 1,
        IO_RETRIES
    ));
    let delay = RETRY_DELAY_MS.saturating_mul(1u64 << attempt.min(5));
    std::thread::sleep(Duration::from_millis(delay));
}

fn read_retry(input: &mut impl Read, buffer: &mut [u8], source: &Path) -> io::Result<usize> {
    for attempt in 0..=IO_RETRIES {
        match input.read(buffer) {
            Ok(n) => return Ok(n),
            Err(e) if retryable(&e) && attempt < IO_RETRIES => {
                retry_wait("reading source", source, attempt, &e);
            }
            Err(e) => return Err(io_at(e, "reading source", source)),
        }
    }
    unreachable!()
}

fn write_all_retry(output: &mut impl Write, bytes: &[u8], destination: &Path) -> io::Result<()> {
    let mut written = 0;
    let mut retries = 0;
    while written < bytes.len() {
        match output.write(&bytes[written..]) {
            Ok(0) => {
                return Err(io_at(
                    io::Error::new(io::ErrorKind::WriteZero, "write returned zero bytes"),
                    "writing destination",
                    destination,
                ));
            }
            Ok(n) => written += n,
            Err(e) if retryable(&e) && retries < IO_RETRIES => {
                retry_wait("writing destination", destination, retries, &e);
                retries += 1;
            }
            Err(e) => return Err(io_at(e, "writing destination", destination)),
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn syncfs_retry(file: &fs::File, destination: &Path) -> io::Result<()> {
    for attempt in 0..=IO_RETRIES {
        if unsafe { libc::syncfs(file.as_raw_fd()) } == 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if retryable(&e) && attempt < IO_RETRIES {
            retry_wait("flushing destination filesystem", destination, attempt, &e);
        } else {
            return Err(io_at(e, "flushing destination filesystem", destination));
        }
    }
    unreachable!()
}

#[cfg(not(target_os = "linux"))]
fn syncfs_retry(_file: &fs::File, _destination: &Path) -> io::Result<()> {
    Ok(())
}

fn copy_file(
    input: &mut fs::File,
    output: &mut fs::File,
    expected: u64,
    source: &Path,
    destination: &Path,
    total: &mut u64,
    pending_sync: &mut u64,
    pacer: &mut Pacer,
    tell: &mut dyn FnMut(u64),
) -> io::Result<u64> {
    let mut buffer = vec![0u8; COPY_BUFFER];
    let mut copied = 0u64;

    while copied < expected {
        let wanted = (expected - copied).min(buffer.len() as u64) as usize;
        let n = read_retry(input, &mut buffer[..wanted], source)?;
        if n == 0 {
            break;
        }

        write_all_retry(output, &buffer[..n], destination)?;
        copied += n as u64;
        *total += n as u64;
        *pending_sync += n as u64;
        tell(*total);
        pacer.pace(n);

        if *pending_sync >= SYNC_INTERVAL {
            syncfs_retry(output, destination)?;
            *pending_sync = 0;
        }
    }

    if copied != expected {
        return Err(io_at(
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("copied {copied} of {expected} bytes"),
            ),
            "reading source",
            source,
        ));
    }

    Ok(copied)
}
fn beside(from: &Path, to: &Path) {
    let (f, t) = (c(&from.to_string_lossy()), c(&to.to_string_lossy())); let mut b = [0u8; 4096]; let n = unsafe { libc::llistxattr(f.as_ptr(), b.as_mut_ptr() as _, b.len()) }; if n <= 0 { return; }
    for k in b[..n as usize].split(|x| *x == 0).filter(|k| !k.is_empty()) { let k = c(&String::from_utf8_lossy(k)); let mut v = [0u8; 65536]; let n = unsafe { libc::lgetxattr(f.as_ptr(), k.as_ptr(), v.as_mut_ptr() as _, v.len()) }; if n >= 0 { unsafe { libc::lsetxattr(t.as_ptr(), k.as_ptr(), v.as_ptr() as _, n as usize, 0); } } }
}
/// The outside of a file: whose it is, what may be done with it, when it was made.
fn clothe(from: &Path, to: &Path, m: &fs::Metadata) -> io::Result<()> {
    let t = c(&to.to_string_lossy()); unsafe { done(libc::lchown(t.as_ptr(), m.uid(), m.gid()))?; if !m.file_type().is_symlink() { done(libc::chmod(t.as_ptr(), m.mode() & 0o7777))?; } } beside(from, to);
    let s = libc::timespec { tv_sec: m.mtime() as _, tv_nsec: m.mtime_nsec() as _ }; unsafe { libc::utimensat(libc::AT_FDCWD, t.as_ptr(), [s, s].as_ptr(), libc::AT_SYMLINK_NOFOLLOW); } Ok(())
}
pub struct Copy<'a> {
    pub tell: &'a mut dyn FnMut(u64),
    /// Excluded paths, relative to the root being copied.
    pub not: &'a dyn Fn(&Path) -> bool,
    links: HashMap<(u64, u64), PathBuf>,
    n: u64,
    pending_sync: u64,
    pacer: Option<Pacer>,
    speed: CopySpeed,
}

impl<'a> Copy<'a> {
    pub fn new(tell: &'a mut dyn FnMut(u64), not: &'a dyn Fn(&Path) -> bool) -> Copy<'a> {
        Self::with_speed(tell, not, CopySpeed::Adaptive)
    }

    pub fn with_speed(
        tell: &'a mut dyn FnMut(u64),
        not: &'a dyn Fn(&Path) -> bool,
        speed: CopySpeed,
    ) -> Copy<'a> {
        Copy {
            tell,
            not,
            links: HashMap::new(),
            n: 0,
            pending_sync: 0,
            pacer: None,
            speed,
        }
    }

    /// Copy the contents of the source folder into the destination folder.
    pub fn all(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        self.pacer = Some(Pacer::new(from, to, self.speed));
        let result = self.dir(from, to, Path::new(""));
        let result = result.and_then(|_| {
            let destination = fs::File::open(to)
                .map_err(|e| io_at(e, "opening destination filesystem", to))?;
            syncfs_retry(&destination, to)?;
            self.pending_sync = 0;
            Ok(())
        });
        self.pacer.take();
        result
    }

    fn dir(&mut self, from: &Path, to: &Path, rel: &Path) -> io::Result<()> {
        let m = from
            .symlink_metadata()
            .map_err(|e| io_at(e, "reading source metadata", from))?;
        if !to.is_dir() {
            fs::create_dir_all(to)
                .map_err(|e| io_at(e, "creating destination directory", to))?;
        }

        let mut entries = Vec::new();
        for entry in fs::read_dir(from)
            .map_err(|e| io_at(e, "reading source directory", from))?
        {
            entries.push(entry.map_err(|e| io_at(e, "reading source directory entry", from))?);
        }
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            let relative = rel.join(entry.file_name());
            if (self.not)(&relative) {
                continue;
            }

            let (source, destination) = (entry.path(), to.join(entry.file_name()));
            let metadata = entry
                .metadata()
                .map_err(|e| io_at(e, "reading source metadata", &source))?;

            if metadata.is_dir() {
                self.dir(&source, &destination, &relative)?;
                self.n += 4096;
            } else {
                self.one(&source, &destination, &metadata)?;
            }
        }

        clothe(from, to, &m)
            .map_err(|e| io_at(e, "setting destination directory metadata", to))
    }

    fn one(&mut self, source: &Path, destination: &Path, metadata: &fs::Metadata) -> io::Result<()> {
        match destination.symlink_metadata() {
            Ok(existing) => {
                if existing.is_dir() && !existing.file_type().is_symlink() {
                    fs::remove_dir_all(destination).map_err(|e| {
                        io_at(e, "removing old destination directory", destination)
                    })?;
                } else {
                    fs::remove_file(destination)
                        .map_err(|e| io_at(e, "removing old destination file", destination))?;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(io_at(e, "checking destination", destination)),
        }

        if metadata.nlink() > 1 {
            if let Some(previous) = self.links.get(&(metadata.dev(), metadata.ino())) {
                fs::hard_link(previous, destination)
                    .map_err(|e| io_at(e, "creating destination hard link", destination))?;
                self.n += metadata.len();
                (self.tell)(self.n);
                return Ok(());
            }
            self.links
                .insert((metadata.dev(), metadata.ino()), destination.into());
        }

        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            let target = fs::read_link(source)
                .map_err(|e| io_at(e, "reading source symlink", source))?;
            std::os::unix::fs::symlink(target, destination)
                .map_err(|e| io_at(e, "creating destination symlink", destination))?;
        } else if file_type.is_file() {
            let mut input = fs::File::open(source)
                .map_err(|e| io_at(e, "opening source file", source))?;
            let mut output = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(destination)
                .map_err(|e| io_at(e, "creating destination file", destination))?;

            copy_file(
                &mut input,
                &mut output,
                metadata.len(),
                source,
                destination,
                &mut self.n,
                &mut self.pending_sync,
                self.pacer.as_mut().expect("copy pacer is initialized"),
                self.tell,
            )?;
        } else {
            let path = c(&destination.to_string_lossy());
            done(unsafe {
                libc::mknod(path.as_ptr(), metadata.mode() as _, metadata.rdev() as _)
            })
            .map_err(|e| io_at(e, "creating destination device", destination))?;
            self.n += 512;
            (self.tell)(self.n);
        }

        clothe(source, destination, metadata)
            .map_err(|e| io_at(e, "setting destination file metadata", destination))?;
        Ok(())
    }
}

#[test] fn as_it_is() {
    let d = std::env::temp_dir().join(format!("astra-tree-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let (a, b) = (d.join("a"), d.join("b")); fs::create_dir_all(a.join("x/y")).unwrap(); fs::create_dir_all(a.join("no")).unwrap(); fs::write(a.join("x/y/f"), "hello").unwrap(); fs::hard_link(a.join("x/y/f"), a.join("x/g")).unwrap(); std::os::unix::fs::symlink("y/f", a.join("x/l")).unwrap(); fs::write(a.join("no/n"), "").unwrap();
    use std::os::unix::fs::PermissionsExt; fs::set_permissions(a.join("x/y/f"), fs::Permissions::from_mode(0o751)).unwrap(); let mut n = 0; let not = |p: &Path| p == Path::new("no"); Copy::new(&mut |k| n = k, &not).all(&a, &b).unwrap();
    assert_eq!(fs::read(b.join("x/g")).unwrap(), b"hello"); assert_eq!(b.join("x/g").metadata().unwrap().ino(), b.join("x/y/f").metadata().unwrap().ino()); assert_eq!(fs::read_link(b.join("x/l")).unwrap(), Path::new("y/f")); assert_eq!(b.join("x/y/f").metadata().unwrap().mode() & 0o7777, 0o751); assert_eq!(a.join("x/y/f").metadata().unwrap().mtime(), b.join("x/y/f").metadata().unwrap().mtime()); assert!(!b.join("no").exists() && n > 5);
    Copy::new(&mut |_| {}, &not).all(&a, &b).unwrap(); let _ = fs::remove_dir_all(&d);
}


#[cfg(test)]
struct FlakyReader {
    input: std::io::Cursor<Vec<u8>>,
    fail_once: bool,
}

#[cfg(test)]
impl Read for FlakyReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.fail_once {
            self.fail_once = false;
            return Err(io::Error::from_raw_os_error(libc::EIO));
        }
        self.input.read(buffer)
    }
}

#[cfg(test)]
struct FlakyWriter {
    output: Vec<u8>,
    fail_once: bool,
    max_write: usize,
}

#[cfg(test)]
impl Write for FlakyWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if self.fail_once {
            self.fail_once = false;
            return Err(io::Error::from_raw_os_error(libc::EIO));
        }
        let n = buffer.len().min(self.max_write);
        self.output.extend_from_slice(&buffer[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn transient_io_errors_are_retried_without_losing_bytes() {
    let expected = b"sequential storage copy with retry".to_vec();
    let mut reader = FlakyReader {
        input: std::io::Cursor::new(expected.clone()),
        fail_once: true,
    };
    let mut read_buffer = [0u8; 128];
    let n = read_retry(&mut reader, &mut read_buffer, Path::new("/source/file")).unwrap();
    assert_eq!(&read_buffer[..n], expected.as_slice());

    let mut writer = FlakyWriter {
        output: Vec::new(),
        fail_once: true,
        max_write: 5,
    };
    write_all_retry(&mut writer, &expected, Path::new("/destination/file")).unwrap();
    assert_eq!(writer.output, expected);
}

#[cfg(test)]
struct DeniedReader;

#[cfg(test)]
impl Read for DeniedReader {
    fn read(&mut self, _buffer: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "read denied"))
    }
}

#[cfg(test)]
struct DeniedWriter;

#[cfg(test)]
impl Write for DeniedWriter {
    fn write(&mut self, _buffer: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::PermissionDenied, "write denied"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn io_errors_identify_source_and_destination_separately() {
    let source = Path::new("/run/astra/root/usr/lib/source-file");
    let mut reader = DeniedReader;
    let read_error = read_retry(&mut reader, &mut [0u8; 1], source).unwrap_err();
    assert!(read_error.to_string().contains("reading source"));
    assert!(read_error.to_string().contains(source.to_str().unwrap()));

    let destination = Path::new("/run/astra-install/root/.astra-new/usr/lib/destination-file");
    let mut writer = DeniedWriter;
    let write_error = write_all_retry(&mut writer, b"x", destination).unwrap_err();
    assert!(write_error.to_string().contains("writing destination"));
    assert!(write_error.to_string().contains(destination.to_str().unwrap()));
}
