// engine/src/plugin_loader.rs

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};

use libloading::Library;

static LOADED_LIBRARY: OnceLock<Mutex<Option<Library>>> = OnceLock::new();

pub fn library_slot() -> &'static Mutex<Option<Library>> {
    LOADED_LIBRARY.get_or_init(|| Mutex::new(None))
}

pub fn load_library(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut slot = library_slot().lock().unwrap();

    // Unload previous library.
    if let Some(old_lib) = slot.take() {
        drop(old_lib);
    }

    // Create data directory.
    let data_dir = PathBuf::from("./data");
    fs::create_dir_all(&data_dir)?;

    // Remove previously copied plugin files.
    for entry in fs::read_dir(&data_dir)? {
        let entry = entry?;
        let file_name = entry.file_name();

        if let Some(name) = file_name.to_str() {
            if name.starts_with("app_") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }

    // Generate unique filename.
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();

    let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("so");

    let copied_path = data_dir.join(format!("app_{}.{}", timestamp, extension));

    // Copy freshly-built plugin.
    fs::copy(path, &copied_path)?;

    *slot = Some(open_library(&copied_path)?);

    println!("Loaded plugin: {}", copied_path.display());

    Ok(())
}

fn open_library(path: &Path) -> Result<Library, libloading::Error> {
    #[cfg(unix)]
    {
        use libloading::os::unix::{Library as UnixLibrary, RTLD_NOW};
        unsafe { UnixLibrary::open(Some(path), RTLD_NOW).map(Library::from) }
    }

    #[cfg(windows)]
    {
        unsafe { Library::new(path) }
    }
}

/// Loads a library where it is, for one that no build will replace while it runs.
pub fn load_library_in_place(path: &Path) -> Result<(), libloading::Error> {
    let library = open_library(path)?;
    *library_slot().lock().unwrap() = Some(library);
    Ok(())
}

// ── Memory locking ────────────────────────────────────────────────────────────
// The plugin is dlopen'd from a file copied into ./data — if the process is
// under memory pressure its text mapping can be swapped out, which makes the
// game stutter horribly. mlockall pins every page of the process instead.
// (Same helper the editor's runner uses.)

pub fn lock_process_memory() {
    #[cfg(unix)]
    {
        extern "C" {
            fn mlockall(flags: i32) -> i32;
        }
        const MCL_CURRENT: i32 = 1;
        const MCL_FUTURE: i32 = 2;

        let result = unsafe { mlockall(MCL_CURRENT | MCL_FUTURE) };
        if result != 0 {
            eprintln!(
                "mlockall failed ({}): process memory may be swapped. \
                 Try: sudo setcap cap_ipc_lock+ep <path_to_binary>",
                std::io::Error::last_os_error()
            );
        } else {
            println!("mlockall: all process memory locked into RAM");
        }
    }
}
