use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

pub const DATABASE: &str = "inspection-test.sqlite3";
const MANIFEST: &str = "manifest.json";
type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

pub fn lock(root: &Path) -> Result<File> {
    let path = root.join(".inspection.lock");
    if path.try_exists()? {
        require_kind(&path, false)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => {
            Err("data directory in use; stop the inspection service first".into())
        }
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

pub(crate) fn require_kind(path: &Path, dir: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = meta.is_symlink();
    if linked || if dir { !meta.is_dir() } else { !meta.is_file() } {
        return Err(format!(
            "expected a regular {}: {}",
            if dir { "directory" } else { "file" },
            path.display()
        )
        .into());
    }
    Ok(())
}

fn photo_names(root: &Path) -> Result<Vec<String>> {
    let photos = root.join("photos");
    require_kind(&photos, true)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(photos)? {
        let entry = entry?;
        require_kind(&entry.path(), false)?;
        let name = entry
            .file_name()
            .into_string()
            .map_err(|_| "invalid photo file name")?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(format!("invalid photo file name: {name}").into());
        }
        names.push(name);
    }
    names.sort_unstable();
    Ok(names)
}

fn digest(path: &Path) -> Result<Value> {
    require_kind(path, false)?;
    let mut file = File::open(path)?;
    let mut sha = Sha256::new();
    let size = io::copy(&mut file, &mut sha)?;
    Ok(json!({"bytes": size, "sha256": format!("{:x}", sha.finalize())}))
}

fn photo_references(db: &Connection, version: i64) -> Result<BTreeSet<String>> {
    let mut query = String::from(
        "SELECT photo FROM record_answers WHERE photo IS NOT NULL AND photo != ''
        UNION SELECT 'crane-' || id FROM crane_photos
        UNION SELECT 'environment-' || id FROM environment_photos
        UNION SELECT 'form-' || id FROM form_reference_photos",
    );
    if version >= 24 {
        query.push_str(" UNION SELECT 'legacy-form-' || id FROM legacy_form_photo_objects");
    }
    let mut stmt = db.prepare(&query)?;
    let names = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(names)
}

pub(crate) fn audit_photos(root: &Path) -> Result<()> {
    require_working_data(root)?;
    require_kind(&root.join(DATABASE), false)?;
    let _lock = lock(root)?;
    let db = Connection::open_with_flags(root.join(DATABASE), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(20..=crate::SCHEMA_VERSION).contains(&version) {
        return Err("unsupported schema for photo audit".into());
    }
    let stored: BTreeSet<_> = photo_names(root)?.into_iter().collect();
    let referenced = photo_references(&db, version)?;
    let missing: Vec<_> = referenced.difference(&stored).collect();
    let orphaned: Vec<_> = stored.difference(&referenced).collect();
    let mut mismatched = Vec::new();
    if version >= 24 {
        let mut q=db.prepare("SELECT 'legacy-form-' || id,size_bytes,sha256 FROM legacy_form_photo_objects ORDER BY id")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            if !stored.contains(&name) {
                continue;
            }
            let expected_size: u64 = row.get(1)?;
            let expected_hash: String = row.get(2)?;
            let actual = digest(&root.join("photos").join(&name))?;
            if actual["bytes"] != expected_size || actual["sha256"] != expected_hash {
                mismatched.push(name);
            }
        }
    }
    println!(
        "{}",
        json!({"format":1,"schema_version":version,"stored_count":stored.len(),"referenced_count":referenced.len(),"missing":missing,"orphaned":orphaned,"mismatched_legacy":mismatched})
    );
    if !missing.is_empty() || !orphaned.is_empty() || !mismatched.is_empty() {
        return Err("photo audit found mismatches; no photos were moved or deleted".into());
    }
    Ok(())
}

fn manifest(root: &Path) -> Result<Value> {
    let db_path = root.join(DATABASE);
    let database = digest(&db_path)?;
    let db = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let integrity: String = db.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if version < 20 || integrity != "ok" || db.prepare("PRAGMA foreign_key_check")?.exists([])? {
        return Err("unsupported schema or SQLite integrity check failed".into());
    }
    let photos: BTreeMap<_, _> = photo_names(root)?
        .into_iter()
        .map(|name| {
            let hash = digest(&root.join("photos").join(&name))?;
            Ok((name, hash))
        })
        .collect::<Result<_>>()?;
    for name in photo_references(&db, version)? {
        if !photos.contains_key(&name) {
            return Err(format!("missing referenced photo: {name}").into());
        }
    }
    if version >= 24 {
        let mut stmt = db.prepare(
            "SELECT 'legacy-form-' || id,size_bytes,sha256 FROM legacy_form_photo_objects",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for row in rows {
            let (name, size, hash) = row?;
            if photos[&name]["bytes"] != size || photos[&name]["sha256"] != hash {
                return Err(format!(
                    "stored legacy form photo differs from imported bytes: {name}"
                )
                .into());
            }
        }
    }
    Ok(json!({"format": 1, "schema": version, "database": database, "photos": photos}))
}

fn copy(src: &Path, dst: &Path) -> Result<()> {
    require_kind(src, false)?;
    let mut output = OpenOptions::new().write(true).create_new(true).open(dst)?;
    io::copy(&mut File::open(src)?, &mut output)?;
    output.sync_all()?;
    Ok(())
}

fn copy_photos(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir(dst.join("photos"))?;
    for name in photo_names(src)? {
        copy(
            &src.join("photos").join(&name),
            &dst.join("photos").join(&name),
        )?;
    }
    Ok(())
}

fn verify(root: &Path) -> Result<Value> {
    require_kind(root, true)?;
    // A published backup is self-contained and has no SQLite sidecars.
    for entry in fs::read_dir(root)? {
        if ![DATABASE, "photos", MANIFEST]
            .iter()
            .any(|name| entry.as_ref().is_ok_and(|e| e.file_name() == *name))
        {
            return Err("unexpected entry in backup".into());
        }
    }
    require_kind(&root.join(MANIFEST), false)?;
    let expected: Value = serde_json::from_reader(File::open(root.join(MANIFEST))?)?;
    if manifest(root)? != expected {
        return Err("backup manifest does not match database or photo bytes".into());
    }
    Ok(expected)
}

fn new_destination(src: &Path, dst: &Path) -> Result<(PathBuf, PathBuf)> {
    let name = dst
        .file_name()
        .ok_or("destination must name a new directory")?;
    let parent = dst
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let dst = parent.join(name);
    if parent.starts_with(src.canonicalize()?) || fs::symlink_metadata(&dst).is_ok() {
        return Err("destination must not exist and must be outside the source directory".into());
    }
    let stage = parent.join(format!(".inspection-incomplete-{}", Uuid::new_v4()));
    fs::create_dir(&stage)?;
    Ok((stage, dst))
}

fn publish(stage: &Path, dst: &Path) -> Result<()> {
    if fs::symlink_metadata(dst).is_ok() {
        return Err("destination appeared during the operation; not overwritten".into());
    }
    fs::rename(stage, dst)?;
    println!("Saved: {}", dst.display());
    Ok(())
}

pub fn require_working_data(root: &Path) -> Result<()> {
    match fs::symlink_metadata(root.join(MANIFEST)) {
        Ok(_) => Err(
            "a backup directory cannot be used as working data; restore to a new directory".into(),
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
pub fn backup(src: &Path, dst: &Path) -> Result<()> {
    require_kind(src, true)?;
    require_working_data(src)?;
    require_kind(&src.join(DATABASE), false)?;
    let _lock = lock(src)?;
    let db = Connection::open_with_flags(src.join(DATABASE), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let (stage, dst) = new_destination(src, dst)?;
    let db_file = stage.join(DATABASE);
    db.execute(
        "VACUUM INTO ?",
        [db_file.to_str().ok_or("invalid destination path")?],
    )?;
    File::options().write(true).open(&db_file)?.sync_all()?;
    copy_photos(src, &stage)?;
    let value = manifest(&stage)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(stage.join(MANIFEST))?;
    serde_json::to_writer_pretty(&mut file, &value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    drop(file);
    publish(&stage, &dst)
}

pub fn restore(src: &Path, dst: &Path) -> Result<()> {
    let expected = verify(src)?;
    let (stage, dst) = new_destination(src, dst)?;
    copy(&src.join(DATABASE), &stage.join(DATABASE))?;
    copy_photos(src, &stage)?;
    if manifest(&stage)? != expected {
        return Err("backup changed while restoring".into());
    }
    publish(&stage, &dst)
}

pub fn check(src: &Path) -> Result<()> {
    let value = verify(src)?;
    println!(
        "Verified backup: schema {}, {} photo files",
        value["schema"],
        value["photos"]
            .as_object()
            .ok_or("invalid photos manifest")?
            .len()
    );
    Ok(())
}
