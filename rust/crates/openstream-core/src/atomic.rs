//! Atomic file replacement via a temporary sibling file and rename.

use std::{
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

/// Write `bytes` to `path` atomically so a crash or failure never leaves a partial file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file");
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_file_name(format!(".{name}.{}.{unique}.tmp", std::process::id()));
    let result = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_file_and_leaves_no_temp() -> std::io::Result<()> {
        let directory = std::env::temp_dir().join(format!(
            "openstream-atomic-test-{}-{}",
            std::process::id(),
            TEMP_COUNTER.load(Ordering::Relaxed)
        ));
        let path = directory.join("nested").join("data.json");
        write_atomic(&path, b"first")?;
        assert_eq!(std::fs::read(&path)?, b"first");
        write_atomic(&path, b"second")?;
        assert_eq!(std::fs::read(&path)?, b"second");
        let entries: Vec<_> =
            std::fs::read_dir(path.parent().expect("parent"))?.collect::<Result<_, _>>()?;
        assert_eq!(entries.len(), 1);
        std::fs::remove_dir_all(directory)?;
        Ok(())
    }
}
