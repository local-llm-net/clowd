fn main() {
    // On Linux x86_64 mullama links llama.cpp as shared libraries
    // (libllama.so.1, libggml*.so.1, plus the runtime-selected
    // libggml-cpu-<isa>.so variants) and copies them next to the binary in
    // target/<profile>/. Its own `-rpath` link args only apply to mullama's
    // targets, so the clowd binary needs its own search path:
    //   $ORIGIN               - dev builds (target/<profile>/clowd)
    //   $ORIGIN/../lib/Clowd  - .deb / AppImage (usr/bin/clowd, libs bundled
    //                           as resources into usr/lib/Clowd)
    // DT_RPATH (not RUNPATH) so it also applies to the libraries' own
    // dependencies (libllama.so.1 -> libggml.so.1, libllama-common.so.1).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags");
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN:$ORIGIN/../lib/Clowd");
    }
    tauri_build::build();
}
