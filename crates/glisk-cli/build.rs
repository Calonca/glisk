//! The page's runtime: the Herdr mod's own `rt.js` (in the repository's `mod/`), so a page binds
//! exactly as Herdr does. Without `mod/` in this checkout, a stub that says so is put in its place:
//! pages keep their markup, and only their script (binding again after a click) is missing.

use std::path::Path;

fn main() {
    let rt = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../mod/rt.js");
    println!("cargo:rerun-if-changed={}", rt.display());
    println!("cargo:rustc-check-cfg=cfg(glisk_no_rt)");
    let text = match std::fs::read_to_string(&rt) {
        Ok(t) => t,
        Err(_) => {
            println!("cargo:rustc-cfg=glisk_no_rt");
            "function states() { throw new Error(\"glisk: this build has no page runtime (mod/rt.js)\"); }\n".to_string()
        }
    };
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("rt.js"),
        text,
    )
    .unwrap();
}
