//! A stick that an image was written on.
use crate::at;
use std::fs::File;

/// Does it begin with an image (ISO 9660) of this name?
pub fn is(f: &File, label: &str) -> bool { let b = at(f, 32768, 2048); b.len() == 2048 && &b[1..6] == b"CD001" && String::from_utf8_lossy(&b[40..72]).trim() == label }
#[test] fn by_its_name() { let p = std::env::temp_dir().join(format!("astra-iso-{}", std::process::id())); let mut b = vec![0u8; 40960]; b[32769..32774].copy_from_slice(b"CD001"); b[32808..32840].copy_from_slice(b"ASTRAOS                         "); std::fs::write(&p, &b).unwrap(); let f = File::open(&p).unwrap(); assert!(is(&f, "ASTRAOS") && !is(&f, "OTHER")); let _ = std::fs::remove_file(p); }
