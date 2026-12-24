fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // an exported game brings its shared libraries in ../lib. Old style tags, since only those also apply to the game's library
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags");
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
    }
}
