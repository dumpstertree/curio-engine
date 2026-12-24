use curio_core::File;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The program at the start of every AppImage (github.com/AppImage/type2-runtime, MIT), and its checksum.
const RUNTIME: &str = "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-";
#[cfg(target_arch = "aarch64")]
const RUNTIME_SHA256: &str = "00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444";
#[cfg(not(target_arch = "aarch64"))]
const RUNTIME_SHA256: &str = "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d";

/// The AppImage runtime, downloaded the first time and kept with the editor's settings.
pub fn runtime(work: &Path, step: &dyn Fn(&str) -> Result<(), String>) -> Result<Vec<u8>, String> {
    let kept = PathBuf::from(File::get_editor_path()).join(format!("appimage-runtime-{}", &RUNTIME_SHA256[..12]));
    if !kept.is_file() || checksum(&kept)? != RUNTIME_SHA256 {
        step("Downloading the AppImage runtime")?;
        let new = work.join("runtime");
        let output = Command::new("curl")
            .args(["-sSfL", "--max-time", "120", "-o"])
            .arg(&new)
            .arg(format!("{RUNTIME}{}", std::env::consts::ARCH))
            .output()
            .map_err(|e| format!("could not run curl: {e}"))?;
        if !output.status.success() {
            return Err(format!("the AppImage runtime could not be downloaded: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        if checksum(&new)? != RUNTIME_SHA256 {
            return Err("the downloaded AppImage runtime is not the expected file".to_string());
        }
        std::fs::create_dir_all(File::get_editor_path()).map_err(|e| e.to_string())?;
        std::fs::copy(&new, &kept).map_err(|e| format!("{}: {e}", kept.display()))?;
    }
    std::fs::read(&kept).map_err(|e| format!("{}: {e}", kept.display()))
}

fn checksum(file: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .arg(file)
        .output()
        .map_err(|e| format!("could not run sha256sum: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    // a name with a backslash in it puts one before the sum
    Ok(text
        .trim_start_matches('\\')
        .split(' ')
        .next()
        .unwrap_or_default()
        .to_string())
}
