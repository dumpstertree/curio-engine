use goblin::elf::Elf;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Libraries every Linux desktop has, and that have to be its own to fit its kernel, drivers and settings: what applies
/// here of the AppImage project's excludelist. A name also stands for the ones that go on after it.
const FROM_THE_SYSTEM: &[&str] = &[
    "ld-linux",
    "libc.so",
    "libm.so",
    "libdl.so",
    "libpthread.so",
    "librt.so",
    "libresolv.so",
    "libutil.so",
    "libnss_",
    "libgcc_s.so",
    "libstdc++.so",
    "libz.so",
    "libexpat.so",
    "libGL",
    "libEGL",
    "libOpenGL",
    "libvulkan.so",
    "libdrm.so",
    "libgbm.so",
    "libX",
    "libxcb.so",
    "libxcb-dri",
    "libwayland-",
    "libasound.so",
    "libjack.so",
    "libpipewire-",
    "libpulse",
    "libudev.so",
    "libsystemd.so",
    "libdbus-1.so",
    "libfontconfig.so",
    "libfreetype.so",
];

/// Loaded by name once a window opens, so no program lists them. Small systems may lack them. They know each other's
/// insides, so they have to be of one version: both come along or neither.
const LOADED_LATER: &[&str] = &["libxkbcommon.so.0", "libxkbcommon-x11.so.0"];

/// What a set of programs and libraries needs from the system it runs on.
#[derive(Debug, Default)]
pub struct SharedLibraries {
    /// The libraries a game has to bring along.
    pub files: Vec<PathBuf>,
    /// Whether the ones a window needs for its keyboard are among them.
    pub keyboard: bool,
    /// The newest version of glibc any of them asks for.
    pub glibc: Option<String>,
}

impl SharedLibraries {
    pub fn of(binaries: &[&Path]) -> Result<SharedLibraries, String> {
        let later = installed(LOADED_LATER).unwrap_or_default();
        let mut binaries = binaries.to_vec();
        binaries.extend(later.iter().map(PathBuf::as_path));
        let mut found = BTreeMap::new();
        for binary in &binaries {
            found.extend(resolve(binary)?);
        }
        let mut result = SharedLibraries {
            files: later.clone(),
            keyboard: !later.is_empty(),
            glibc: None,
        };
        let mut seen: BTreeSet<String> = later
            .iter()
            .filter_map(|x| Some(x.file_name()?.to_string_lossy().to_string()))
            .collect();
        let mut open: Vec<PathBuf> = binaries.iter().map(|x| x.to_path_buf()).collect();
        while let Some(file) = open.pop() {
            let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let elf = Elf::parse(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
            for version in glibc_versions(&elf) {
                if result
                    .glibc
                    .as_ref()
                    .is_none_or(|old| number(old) < number(&version))
                {
                    result.glibc = Some(version);
                }
            }
            for name in &elf.libraries {
                if from_the_system(name) || !seen.insert(name.to_string()) {
                    continue;
                }
                let path = found
                    .get(*name)
                    .ok_or_else(|| format!("{} needs {name}, which is not on this computer", file.display()))?;
                result.files.push(path.clone());
                open.push(path.clone());
            }
        }
        Ok(result)
    }
}

pub fn from_the_system(library: &str) -> bool {
    FROM_THE_SYSTEM.iter().any(|x| library.starts_with(x))
}

/// Where the loader finds `names`, for this computer's own architecture; None unless it finds them all.
fn installed(names: &[&str]) -> Option<Vec<PathBuf>> {
    let arch = if cfg!(target_arch = "aarch64") { "AArch64" } else { "x86-64" };
    // not in the path of every user
    let output = ["ldconfig", "/sbin/ldconfig"]
        .iter()
        .find_map(|program| Command::new(program).arg("-p").output().ok());
    let list = output.map_or(String::new(), |x| String::from_utf8_lossy(&x.stdout).to_string());
    names
        .iter()
        .map(|name| {
            list.lines().find_map(|line| {
                let (library, path) = line.trim().split_once(" => ")?;
                let (library, kind) = library.split_once(" (")?;
                (library == *name && kind.contains(arch)).then(|| PathBuf::from(path))
            })
        })
        .collect()
}

/// Where the loader finds each library that `binary` and its libraries ask for.
fn resolve(binary: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let output = Command::new("ldd")
        .arg(binary)
        .output()
        .map_err(|e| format!("could not run ldd: {e}"))?;
    if !output.status.success() {
        return Err(format!("ldd {}: {}", binary.display(), String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().split_once(" => "))
        .filter_map(|(name, rest)| {
            let (path, _) = rest.rsplit_once(" (")?;
            path.starts_with('/')
                .then(|| (name.to_string(), PathBuf::from(path)))
        })
        .collect())
}

fn glibc_versions(elf: &Elf) -> Vec<String> {
    let Some(needed) = &elf.verneed else { return vec![] };
    needed
        .iter()
        .flat_map(|library| library.iter().map(|x| x.vna_name).collect::<Vec<_>>())
        .filter_map(|name| {
            elf.dynstrtab
                .get_at(name)?
                .strip_prefix("GLIBC_")
                .map(str::to_string)
        })
        .collect()
}

fn number(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}
