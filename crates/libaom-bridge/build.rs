use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=ffi/bridge.h");
    println!("cargo:rerun-if-changed=ffi/bridge.c");
    println!("cargo:rerun-if-env-changed=LIBAOM_SRC");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let aom_src = env::var_os("LIBAOM_SRC")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.join("../../third_party/libaom"));
    if !aom_src.join("CMakeLists.txt").is_file() {
        panic!(
            "libaom sources not found at {}.\nFetch the vendored encoder first:\n\n    git submodule update --init --depth 1 third_party/libaom\n",
            aom_src.display()
        );
    }

    let target = env::var("TARGET").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let is_windows = target_os == "windows";
    let target_features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
    let has_feature = |feat: &str| target_features.split(',').any(|f| f == feat);
    let wants_static_crt = has_feature("crt-static");
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let is_release = profile != "debug";
    let build_type = if !is_release { "Debug" } else { "Release" };

    // Encoder only: no decoder, tools, tests, examples or docs, and a
    // position-independent static library because it ends up in a cdylib.
    let mut cfg = cmake::Config::new(&aom_src);
    cfg.profile(build_type)
        .define("ENABLE_TESTS", "OFF")
        .define("ENABLE_TOOLS", "OFF")
        .define("ENABLE_EXAMPLES", "OFF")
        .define("ENABLE_DOCS", "OFF")
        .define("ENABLE_TESTDATA", "OFF")
        .define("CONFIG_AV1_DECODER", "0")
        .define("CONFIG_WEBM_IO", "0")
        .define("CONFIG_HIGHWAY", "1")
        .define("CONFIG_PIC", "1")
        .define("CMAKE_POSITION_INDEPENDENT_CODE", "ON")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        .build_target("aom");

    // x86 builds need nasm for the assembly kernels; without it libaom falls
    // back to C only, which is several times slower.
    if arch == "x86_64" || arch == "x86" {
        cfg.define("ENABLE_NASM", "ON");
    }
    // Highway's HWY_BROKEN_MSVC disables AVX-512 targets on MSVC, and libaom's
    // convolve_2d_sr_hwy_avx512.cc does not build without 512-bit lanes /
    // GCC/Clang builtins. Keep CONFIG_HIGHWAY=1 for SSE4/AVX2 and disable AVX512.
    if target.contains("windows-msvc") {
        cfg.define("ENABLE_AVX512", "OFF");
    }
    if arch == "x86_64" && has_feature("avx2") {
        if target.contains("windows-msvc") {
            cfg.cflag("/arch:AVX2");
            cfg.cxxflag("/arch:AVX2");
        } else {
            cfg.cflag("-mavx2");
            cfg.cxxflag("-mavx2");
        }
    }
    if is_windows {
        let runtime = if wants_static_crt {
            "MultiThreaded"
        } else {
            "MultiThreadedDLL"
        };
        cfg.define("CMAKE_MSVC_RUNTIME_LIBRARY", runtime);
    }

    let dst = cfg.build();
    let build_root = dst.join("build");
    println!("cargo:rustc-link-search=native={}", build_root.display());
    if is_windows {
        println!(
            "cargo:rustc-link-search=native={}",
            build_root.join(build_type).display()
        );
    }
    println!("cargo:rustc-link-lib=static=aom");
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=c++");
    } else if target_os == "linux" {
        println!("cargo:rustc-link-lib=stdc++");
        println!("cargo:rustc-link-lib=m");
        println!("cargo:rustc-link-lib=pthread");
    }

    let mut build = cc::Build::new();
    build
        .file(manifest_dir.join("ffi/bridge.c"))
        .include(manifest_dir.join("ffi"))
        .include(&aom_src)
        .flag_if_supported("-Wno-unused-parameter");
    if is_release {
        build.define("NDEBUG", None);
    }
    if is_windows {
        if wants_static_crt {
            build.flag_if_supported("/MT");
        } else {
            build.flag_if_supported("/MD");
        }
    }
    build.compile("lukisan_libaom_bridge");
}
