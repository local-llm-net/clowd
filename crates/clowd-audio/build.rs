//! Builds the vendored whisper.cpp (see `whisper.cpp/`, upstream
//! ggml-org/whisper.cpp @ c331e9ca, MIT) plus a tiny C shim.
//!
//! whisper.cpp is compiled against the ggml headers of the mullama build and
//! its ggml_* references are resolved by the ggml that mullama links. There is
//! exactly one ggml in the process: a second, statically linked copy (what
//! whisper-rs-sys does) gets its symbols exported from the executable and
//! interposed over mullama's libggml/libllama, which crashed Clowd at startup
//! inside ggml_backend_load_all().

use std::env;
use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let whisper = manifest.join("whisper.cpp");
    let shim = manifest.join("shim").join("clowd_whisper.cpp");

    // Exported by mullama's build script (`links = "mullama"`).
    let ggml_include = env::var("DEP_MULLAMA_INCLUDE").expect(
        "DEP_MULLAMA_INCLUDE is not set: clowd-audio needs a mullama that exports \
         its ggml headers (`links = \"mullama\"`)",
    );

    println!("cargo:rerun-if-changed=whisper.cpp");
    println!("cargo:rerun-if-changed={}", shim.display());

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .include(whisper.join("include"))
        .include(whisper.join("src"))
        .include(&ggml_include)
        .define("WHISPER_VERSION", "\"1.9.6\"")
        // Unoptimized whisper.cpp is unusably slow; always optimize it, even
        // in debug builds of the Rust code.
        .opt_level(3)
        .define("NDEBUG", None::<&str>)
        .warnings(false)
        .file(whisper.join("src").join("whisper.cpp"))
        .file(
            whisper
                .join("src")
                .join("aneforge")
                .join("whisper-aneforge.cpp"),
        )
        .file(&shim);
    if target_env == "msvc" {
        build
            .define("_USE_MATH_DEFINES", None::<&str>)
            .flag("/utf-8");
    }
    if target_os == "linux" || target_os == "android" {
        build.define("_GNU_SOURCE", None::<&str>);
    }
    build.compile("clowd_whisper");

    // In mullama's shared-library mode the ggml symbols live in
    // libggml-base/libggml; make the dependency explicit for this archive.
    // (In static mode mullama links ggml with +whole-archive already.)
    if env::var("DEP_MULLAMA_SHARED").as_deref() == Ok("1") {
        if let Ok(lib_dir) = env::var("DEP_MULLAMA_LIB_DIR") {
            println!("cargo:rustc-link-search=native={}", lib_dir);
        }
        println!("cargo:rustc-link-lib=dylib=ggml");
        println!("cargo:rustc-link-lib=dylib=ggml-base");
    }
}
