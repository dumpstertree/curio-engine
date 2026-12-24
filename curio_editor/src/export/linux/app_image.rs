use backhand::compression::Compressor;
use backhand::{FilesystemCompressor, FilesystemWriter, NodeHeader};
use std::fs::File;
use std::io::{Cursor, Seek, SeekFrom, Write};
use std::path::Path;

/// Writes `folder` as an AppImage: `runtime`, a program that mounts what follows it and starts the `AppRun` in there.
pub fn write_app_image(folder: &Path, runtime: &[u8], to: &Path) -> Result<(), String> {
    let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", to.display());
    let mut files = FilesystemWriter::default();
    // the runtime reads this one everywhere, and it needs no C library here
    files.set_compressor(FilesystemCompressor::new(Compressor::Gzip, None).map_err(|e| failed(&e))?);
    files.set_root_mode(0o755);
    add(&mut files, folder, "")?;

    let mut out = File::create(to).map_err(|e| failed(&e))?;
    out.write_all(runtime).map_err(|e| failed(&e))?;
    files
        .write_with_offset(&mut out, runtime.len() as u64)
        .map_err(|e| failed(&e))?;
    out.seek(SeekFrom::End(0)).map_err(|e| failed(&e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        out.set_permissions(std::fs::Permissions::from_mode(0o755))
            .map_err(|e| failed(&e))?;
    }
    out.sync_all().map_err(|e| failed(&e))
}

fn add(files: &mut FilesystemWriter, folder: &Path, inside: &str) -> Result<(), String> {
    let failed = |path: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let mut entries: Vec<_> = std::fs::read_dir(folder)
        .map_err(|e| failed(folder, &e))?
        .flatten()
        .collect();
    entries.sort_by_key(|x| x.file_name());
    for entry in entries {
        let path = entry.path();
        let name = format!("{inside}/{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type().map_err(|e| failed(&path, &e))?;
        if kind.is_symlink() {
            let target = std::fs::read_link(&path).map_err(|e| failed(&path, &e))?;
            files
                .push_symlink(target, &name, header(0o777))
                .map_err(|e| failed(&path, &e))?;
        } else if kind.is_dir() {
            files
                .push_dir(&name, header(0o755))
                .map_err(|e| failed(&path, &e))?;
            add(files, &path, &name)?;
        } else {
            let bytes = std::fs::read(&path).map_err(|e| failed(&path, &e))?;
            files
                .push_file(Cursor::new(bytes), &name, header(mode(&path)))
                .map_err(|e| failed(&path, &e))?;
        }
    }
    Ok(())
}

fn header(permissions: u16) -> NodeHeader {
    NodeHeader { permissions, ..NodeHeader::default() }
}

/// Programs and libraries may be run, everything else only read.
fn mode(path: &Path) -> u16 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::metadata(path).is_ok_and(|x| x.permissions().mode() & 0o100 != 0) {
            return 0o755;
        }
    }
    0o644
}
