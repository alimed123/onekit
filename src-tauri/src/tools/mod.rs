pub mod background;
pub mod color;
pub mod convert;
pub mod dev;
pub mod pdf;
pub mod qr;
pub mod units;

use std::path::{Path, PathBuf};

use crate::error::{fail, AppResult};

pub fn unique_path(dir: &Path, file_name: &str) -> PathBuf {
    let direct = dir.join(file_name);
    if !direct.exists() {
        return direct;
    }
    let path = Path::new(file_name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    let ext = path.extension().and_then(|value| value.to_str());
    for index in 2..10_000 {
        let name = match ext {
            Some(ext) => format!("{stem}-{index}.{ext}"),
            None => format!("{stem}-{index}"),
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    direct
}

pub fn copy_file(from: &Path, to: &Path) -> AppResult<u64> {
    if from == to {
        return Err(fail("Choose a different destination."));
    }
    if let Some(parent) = to.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let bytes = std::fs::copy(from, to).map_err(|err| {
        fail(format!(
            "Could not copy {} to {}: {err}",
            from.display(),
            to.display()
        ))
    })?;
    Ok(bytes)
}
