//! Crash-safe output (adapted from PrivaVault): write a hidden temp sibling, then move it into
//! place only when everything succeeded. A partial file is removed on drop.

use crate::model::{Error, Result};
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct AtomicFile {
    tmp: PathBuf,
    file: Option<File>,
}

impl AtomicFile {
    pub fn create(dest: &Path) -> Result<Self> {
        let dir = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        loop {
            // unique per process and call; create_new refuses to reuse anything already there
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let tmp = dir.join(format!(".{name}.{}-{n}.pcpart", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&tmp) {
                Ok(file) => return Ok(AtomicFile { tmp, file: Some(file) }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }

    pub fn write_all(&mut self, data: &[u8]) -> Result<()> {
        let f = self.file.as_mut().expect("file open until commit");
        f.write_all(data)?;
        f.sync_all()?;
        Ok(())
    }

    pub fn file(&mut self) -> &mut File {
        self.file.as_mut().expect("file open until commit")
    }

    /// Moves the temp file to `dest`. Without `overwrite` an existing `dest` is never replaced,
    /// even if it appears between our check and the move.
    pub fn commit(mut self, dest: &Path, overwrite: bool) -> Result<()> {
        drop(self.file.take());
        if overwrite {
            // replacing a file must not widen who can read it
            if let Ok(m) = std::fs::metadata(dest) {
                std::fs::set_permissions(&self.tmp, m.permissions())?;
            }
            std::fs::rename(&self.tmp, dest)?;
        } else {
            rename_no_clobber(&self.tmp, dest)?;
        }
        Ok(())
    }
}

/// A hard link fails if `dest` exists, which makes the no-clobber check atomic. File systems
/// without hard links (FAT/exFAT USB sticks) fall back to check-then-rename.
fn rename_no_clobber(tmp: &Path, dest: &Path) -> Result<()> {
    match std::fs::hard_link(tmp, dest) {
        Ok(()) => {
            let _ = std::fs::remove_file(tmp);
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(Error::Exists(dest.to_path_buf())),
        Err(_) => {
            if std::fs::symlink_metadata(dest).is_ok() {
                return Err(Error::Exists(dest.to_path_buf()));
            }
            std::fs::rename(tmp, dest)?;
            Ok(())
        }
    }
}

impl Drop for AtomicFile {
    fn drop(&mut self) {
        drop(self.file.take());
        let _ = std::fs::remove_file(&self.tmp);
    }
}
