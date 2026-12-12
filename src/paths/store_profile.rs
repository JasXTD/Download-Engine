//! Import a closed, pre-Store queue before the first Store database is opened.
//! Publish a separate, validated snapshot. The source and download destinations stay in place.
use super::{OLD_PROFILE_FOLDER, PROFILE_FOLDER};
use anyhow::{Context, Result, ensure};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
};

fn ordinary(path: &Path, directory: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            ensure!(
                m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
                    && if directory { m.is_dir() } else { m.is_file() },
                "Unexpected file or link in profile: {}",
                path.display()
            );
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn read_closed(path: &Path) -> Result<File> {
    let f = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)
        .context("Close the earlier Download Engine and its browser transfers before importing its queue")?;
    let m = f.metadata()?;
    ensure!(
        m.is_file() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
        "Invalid profile file"
    );
    Ok(f)
}

fn copy_file(mut file: &File, to: &Path) -> Result<()> {
    let mut output = File::create_new(to)?;
    let len = file.metadata()?.len();
    ensure!(
        std::io::copy(&mut file, &mut output)? == len,
        "Profile file changed during import"
    );
    output.sync_all()?;
    Ok(())
}

fn copy_directory(from: &Path, to: &Path, depth: usize) -> Result<()> {
    ensure!(depth < 64, "Profile directory nested too deeply");
    // Pin every parent and this directory while enumerating its children.
    let _guard = crate::download_file::guard_parents(&from.join("entry"))?;
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let dest = to.join(entry.file_name());
        let m = fs::symlink_metadata(&path)?;
        ensure!(
            m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Linked profile entries cannot be imported"
        );
        if m.is_dir() {
            copy_directory(&path, &dest, depth + 1)?;
        } else {
            copy_file(&read_closed(&path)?, &dest)?;
        }
    }
    Ok(())
}

const INITIALIZED: &str = "store-profile.ready";

pub(super) fn ready(dest: &Path) -> Result<bool> {
    Ok(ordinary(dest, true)?
        && (ordinary(&dest.join("queue.sqlite3"), false)?
            || ordinary(&dest.join(INITIALIZED), false)?))
}

pub(super) fn import_if_present(
    local: &Path,
    dest: &Path,
    confirm: impl FnOnce(&Path) -> bool,
) -> Result<()> {
    let private = dest.parent().context("Missing private profile parent")?;
    ensure!(
        local.is_absolute() && dest.is_absolute(),
        "Invalid profile location"
    );
    fs::create_dir_all(private)?;
    let _parents = crate::download_file::guard_parents(dest)?;
    let gate = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(private.join("queue-import.lock"))?;
    gate.lock()?;
    if ready(dest)? {
        // Earlier or concurrent Store startup already selected its own profile.
        return Ok(());
    }
    let mut existing = None;
    for name in [PROFILE_FOLDER, OLD_PROFILE_FOLDER] {
        let folder = local.join(name);
        if ordinary(&folder, true)? && ordinary(&folder.join("queue.sqlite3"), false)? {
            existing = Some(folder);
            break;
        }
    }
    let Some(from) = existing.filter(|source| confirm(source)) else {
        fs::create_dir_all(dest)?;
        File::create_new(dest.join(INITIALIZED))?.sync_all()?;
        return Ok(());
    };
    let _source = crate::download_file::guard_parents(&from.join("queue.sqlite3"))?;
    // These read handles deny writes and deletion throughout the snapshot, including from
    // an older executable that has never heard of the Store import lock.
    let db = read_closed(&from.join("queue.sqlite3"))?;
    let mut held = Vec::new();
    for name in [
        "desktop.lock",
        "profile-migration.lock",
        "queue.sqlite3-wal",
        "queue.sqlite3-journal",
    ] {
        let path = from.join(name);
        if ordinary(&path, false)? {
            held.push((name, read_closed(&path)?));
        }
    }
    let scratch = tempfile::Builder::new()
        .prefix("queue-import-")
        .tempdir_in(private)?;
    let staged = scratch.path().join("profile");
    fs::create_dir(&staged)?;
    copy_file(&db, &staged.join("queue.sqlite3"))?;
    for (name, file) in &held {
        if name.starts_with("queue.sqlite3-") {
            copy_file(file, &staged.join(name))?;
        }
    }
    // Only application-owned data. Published/downloaded files remain at their original paths.
    for name in ["parts", "torrents", "themes", "script-runtime"] {
        let path = from.join(name);
        if ordinary(&path, true)? {
            copy_directory(&path, &staged.join(name), 0)?;
        }
    }
    {
        let conn = rusqlite::Connection::open_with_flags(
            staged.join("queue.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        conn.pragma_update(None, "trusted_schema", false)?;
        ensure!(
            conn.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))? == "ok",
            "The earlier queue failed its database integrity check"
        );
        let _: i64 = conn.query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))?;
    }
    // Windows cannot replace an empty directory. remove_dir refuses a nonempty one.
    if ordinary(dest, true)? {
        fs::remove_dir(dest).context("The private profile folder already contains files. Back it up before importing the earlier queue")?;
    }
    // On Windows rename fails if another profile already occupies the destination.
    fs::rename(&staged, dest).context("Could not publish the imported Store queue")?;
    Ok(())
}
