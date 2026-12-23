use std::path::{Path, PathBuf};
use std::process::Command;

/// Stamps the build with a hash of this crate's code and compiler. A host and a game pass each other this crate's types as plain
/// memory, so a game built from other code crashes its host; comparing the two stamps first turns that into a message.
fn main() {
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");
    let mut files = vec![];
    collect(Path::new("src"), &mut files);
    files.sort();

    let mut hash = Fnv(0xcbf29ce484222325);
    for file in files {
        hash.add(file.to_string_lossy().as_bytes());
        hash.add(&std::fs::read(&file).unwrap_or_default());
    }
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let version = Command::new(rustc).arg("-vV").output();
    hash.add(&version.map(|x| x.stdout).unwrap_or_default());
    println!("cargo:rustc-env=CURIO_ENGINE_STAMP={}", hash.0);
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}

// the standard hasher may change between compilers; this one gives every build the same answer
struct Fnv(u64);
impl Fnv {
    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ *byte as u64).wrapping_mul(0x100000001b3);
        }
    }
}
