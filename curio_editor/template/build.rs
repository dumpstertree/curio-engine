// Builds every asset listed in asset.manifest into the game. The editor keeps that file up to date.
use serde::Deserialize;
use std::{collections::HashSet, env, fs, path::Path};

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    manifest: Option<Vec<Entry>>,
}

#[derive(Deserialize)]
struct Entry {
    id: i16,
    uri: String,
}

fn main() {
    println!("cargo:rerun-if-changed=asset.manifest");
    let text = fs::read_to_string("asset.manifest").expect("asset.manifest could not be read");
    let manifest: Manifest = serde_yaml::from_str(&text).expect("asset.manifest is not valid");

    let root = env::var("CARGO_MANIFEST_DIR").unwrap();
    let mut ids = HashSet::new();
    let mut listings = String::new();
    for Entry { id, uri } in manifest.manifest.unwrap_or_default() {
        assert!(ids.insert(id), "asset.manifest: two assets have the id {id}, one of them is '{uri}'");
        let path = Path::new(&root).join(&uri);
        let size = fs::metadata(&path)
            .unwrap_or_else(|_| panic!("asset.manifest: '{uri}' does not exist"))
            .len();
        assert!(size > 0, "asset.manifest: '{uri}' is an empty file");
        println!("cargo:rerun-if-changed={uri}");
        listings.push_str(&format!("({uri:?}.to_string(), {id}, AssetDatabaseListing::Embedded(include_bytes!({path:?}).to_vec())),\n"));
    }

    let code = format!("pub fn generated_assets() -> Vec<(String, i16, AssetDatabaseListing)> {{\n    vec![\n{listings}    ]\n}}\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("assets.rs"), code).unwrap();
}
