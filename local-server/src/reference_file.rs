use crate::{internal, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, io::Write, path::Path};

pub fn store(path: &Path, bytes: &[u8], commit: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(internal)?;
    let result = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(internal)
        .and_then(|()| commit());
    drop(file);
    if result.is_err() {
        if let Err(e) = fs::remove_file(path) {
            eprintln!("reference photo cleanup failed: {e}");
        }
    }
    result
}
pub fn inline(path: &Path, mime: &str) -> Result<String> {
    let bytes = fs::read(path).map_err(internal)?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}
