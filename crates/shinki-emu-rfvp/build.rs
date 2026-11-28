use shinki_emu_build::{BuildAsset, CoreBuildManifest, write_core_build_manifest};
use std::{env, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("missing CARGO_MANIFEST_DIR")?)
        .join("../..")
        .canonicalize()?;
    let mut manifest = CoreBuildManifest::new("rfvp", "rust-cdylib")?;
    if manifest.target.ends_with("-apple-darwin") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/libshinki_emu_rfvp.dylib");
    }
    if manifest.target.ends_with("-apple-ios") || manifest.target.ends_with("-apple-ios-sim") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-install_name,@rpath/rfvp.framework/rfvp");
    }
    for path in [
        "LICENSE",
        "crates/shinki-emu-rfvp/THIRD_PARTY_NOTICES.md",
        "crates/shinki-emu-rfvp/MODIFICATIONS.md",
        "crates/na_mpeg2_decoder/NOTICE.md",
        "crates/na_mpeg2_decoder/LICENSE-LGPL-2.1",
        "crates/na_mpeg2_decoder/LICENSE-MPL-2.0",
        "crates/na_wmv_player/NOTICE.md",
        "crates/na_wmv_player/LICENSE-LGPL-2.1",
        "crates/na_wmv_player/LICENSE-MPL-2.0",
    ] {
        manifest.licenses.push(BuildAsset {
            source: root.join(path),
            dest: format!("licenses/rfvp/{path}"),
        });
    }
    write_core_build_manifest(&manifest)?;
    Ok(())
}
