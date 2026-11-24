use std::env;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    write(&out, "memory.x", include_bytes!("memory.x"));
    write(&out, "device.x", include_bytes!("device.x"));

    println!("cargo:rustc-link-search={}", out.display());
    println!("cargo:rerun-if-changed=memory.x");
    println!("cargo:rerun-if-changed=device.x");
}

/// The linker finds `memory.x` and `device.x` through the OUT_DIR search path.
fn write(out: &Path, name: &str, contents: &[u8]) {
    File::create(out.join(name))
        .unwrap()
        .write_all(contents)
        .unwrap();
}
