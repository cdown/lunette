//! Embed the comctl32 v6 manifest in tests and examples. Applications need their own manifest.

fn main() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("res/app.manifest");
    println!("cargo:rerun-if-changed=res/app.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
}
