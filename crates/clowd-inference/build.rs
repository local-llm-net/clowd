use std::{env, path::PathBuf};

fn main() {
    // Static mtmd-helper references llama.cpp's private vendor::hash target.
    // The pinned mullama builds it but doesn't link it or install the archive.
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("DEP_MULLAMA_SHARED").as_deref() == Ok("1")
    {
        return;
    }
    let lib = PathBuf::from(env::var_os("DEP_MULLAMA_LIB_DIR").expect("mullama library directory"));
    let hash = lib.parent().unwrap().join("build/vendor/hash");
    let config = if env::var("PROFILE").as_deref() == Ok("debug") {
        "Debug"
    } else {
        "Release"
    };
    for path in [hash.join(config), hash.join("RelWithDebInfo"), hash, lib] {
        if path.join("vendor-hash.lib").is_file() || path.join("libvendor-hash.a").is_file() {
            println!("cargo:rustc-link-search=native={}", path.display());
            println!("cargo:rustc-link-lib=static=vendor-hash");
            break;
        }
    }
}
