use std::env;
use std::fs;
use std::path::{Path, PathBuf};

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
    // Never -O0: libaom 3.15.3 with CONFIG_HIGHWAY under clang 23 emits corrupt AV1 frames
    // there (and is 5-10x slower), and cmake-rs's explicit profile ignores OPT_LEVEL.
    let build_type = if is_release {
        "Release"
    } else {
        "RelWithDebInfo"
    };
    let is_clang_cl = cc::Build::new().get_compiler().is_like_clang_cl();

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
    if is_windows {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let project_include = write_win_hwy_shim(&aom_src, &out_dir);
        cfg.define("CMAKE_PROJECT_AOM_INCLUDE", cmake_path(&project_include));
    }

    // x86 builds need nasm for the assembly kernels; without it libaom falls
    // back to C only, which is several times slower.
    if arch == "x86_64" || arch == "x86" {
        cfg.define("ENABLE_NASM", "ON");
    }
    // Highway's HWY_BROKEN_MSVC disables AVX-512 targets on cl.exe, and libaom's
    // convolve_2d_sr_hwy_avx512.cc does not build without 512-bit lanes /
    // GCC/Clang builtins. With clang-cl, Highway enables AVX-512 cleanly.
    if target.contains("windows-msvc") && !is_clang_cl {
        cfg.define("ENABLE_AVX512", "OFF");
    }
    if arch == "x86_64" && has_feature("avx2") {
        if target.contains("windows-msvc") && !is_clang_cl {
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
        if is_clang_cl {
            cfg.cxxflag("-D_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH");
            if !has_cmake_generator(&target) {
                if has_ninja() {
                    cfg.generator("Ninja");
                } else {
                    cfg.generator_toolset("ClangCL");
                }
            }
        }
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

fn has_cmake_generator(target: &str) -> bool {
    let target_u = target.replace('-', "_");
    env::var_os(format!("CMAKE_GENERATOR_{target}")).is_some()
        || env::var_os(format!("CMAKE_GENERATOR_{target_u}")).is_some()
        || env::var_os("CMAKE_GENERATOR").is_some()
}

fn has_ninja() -> bool {
    std::process::Command::new("ninja")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Generate header shims in `OUT_DIR` so libaom 3.15.3 links with `CONFIG_HIGHWAY=1`
/// on the Windows C++ ABI without modifying the vendored `third_party/libaom`
/// submodule:
///
/// 1. `av1/common/warped_motion.h` lacks `extern "C"`, causing MSVC C++ name
///    mangling on `av1_warped_filter` and `av1_filter_8bit` (LNK2019).
/// 2. `third_party/highway/hwy/base.h` under `-DHWY_HEADER_ONLY` defines COMDAT
///    `inline void hwy::Abort`/`Warn`, colliding with `jpegli-bridge`'s non-inline
///    `hwy/abort.cc` object in `_lukisan` (LNK2005).
/// 3. `av1/common/convolve_2d_sr_hwy.h` defines 3 lambdas inside function templates
///    without `HWY_ATTR`, which fails on clang-cl 23+ under `-march=skylake-avx512`
///    because `#pragma clang attribute` does not propagate `HWY_AVX3_DL` (`vpclmulqdq`)
///    to template lambdas on Windows (see `hwy/contrib/algo/copy-inl.h`).
fn write_win_hwy_shim(aom_src: &Path, out_dir: &Path) -> PathBuf {
    let shim_dir = out_dir.join("win_hwy_shim");

    let warped_src = aom_src.join("av1/common/warped_motion.h");
    println!("cargo:rerun-if-changed={}", warped_src.display());
    let warped = read_normalized(&warped_src);
    let warped = replace_once(
        &warped,
        "extern const WarpedFilterCoeff\n    av1_warped_filter",
        "#ifdef __cplusplus\nextern \"C\" {\n#endif\nextern const WarpedFilterCoeff\n    av1_warped_filter",
        "av1/common/warped_motion.h start",
    );
    let warped = replace_once(
        &warped,
        "#endif  // AOM_AV1_COMMON_WARPED_MOTION_H_",
        "#ifdef __cplusplus\n}\n#endif\n#endif  // AOM_AV1_COMMON_WARPED_MOTION_H_",
        "av1/common/warped_motion.h end",
    );
    write_if_changed(&shim_dir.join("av1/common/warped_motion.h"), &warped);

    let base_src = aom_src.join("third_party/highway/hwy/base.h");
    println!("cargo:rerun-if-changed={}", base_src.display());
    let base = read_normalized(&base_src);
    let base = replace_once(
        &base,
        "HWY_DLLEXPORT inline void HWY_FORMAT(3, 4)\n    Warn(",
        "HWY_DLLEXPORT inline void HWY_FORMAT(3, 4)\n    AomWarn(",
        "hwy/base.h Warn",
    );
    let base = replace_once(
        &base,
        "HWY_DLLEXPORT HWY_NORETURN inline void HWY_FORMAT(3, 4)\n    Abort(",
        "HWY_DLLEXPORT HWY_NORETURN inline void HWY_FORMAT(3, 4)\n    AomAbort(",
        "hwy/base.h Abort",
    );
    let base = replace_once(
        &base,
        "::hwy::Warn(__FILE__, __LINE__, format, ##__VA_ARGS__)",
        "::hwy::AomWarn(__FILE__, __LINE__, format, ##__VA_ARGS__)",
        "hwy/base.h HWY_WARN",
    );
    let base = replace_once(
        &base,
        "::hwy::Abort(__FILE__, __LINE__, format, ##__VA_ARGS__)",
        "::hwy::AomAbort(__FILE__, __LINE__, format, ##__VA_ARGS__)",
        "hwy/base.h HWY_ABORT",
    );
    write_if_changed(&shim_dir.join("third_party/highway/hwy/base.h"), &base);

    let sr_src = aom_src.join("av1/common/convolve_2d_sr_hwy.h");
    println!("cargo:rerun-if-changed={}", sr_src.display());
    let sr = read_normalized(&sr_src);
    let sr = replace_once(
        &sr,
        "auto round_and_store = [&](IVec32 sum, int y) {",
        "auto round_and_store = [&](IVec32 sum, int y) HWY_ATTR {",
        "convolve_2d_sr_hwy.h round_and_store",
    );
    let sr = replace_once(
        &sr,
        "auto convolve_horizontal = [&](auto data_vec) {",
        "auto convolve_horizontal = [&](auto data_vec) HWY_ATTR {",
        "convolve_2d_sr_hwy.h convolve_horizontal",
    );
    let sr = replace_once(
        &sr,
        "auto compute_h_row_block = [&](int row_idx) {",
        "auto compute_h_row_block = [&](int row_idx) HWY_ATTR {",
        "convolve_2d_sr_hwy.h compute_h_row_block",
    );
    write_if_changed(&shim_dir.join("av1/common/convolve_2d_sr_hwy.h"), &sr);

    let project_include = out_dir.join("win_hwy_project_include.cmake");
    let cmake_body = format!(
        "include_directories(\"$<$<COMPILE_LANGUAGE:CXX>:{}>\")\n",
        cmake_path(&shim_dir)
    );
    write_if_changed(&project_include, &cmake_body);
    project_include
}

fn read_normalized(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

fn replace_once(text: &str, needle: &str, replacement: &str, label: &str) -> String {
    assert_eq!(
        text.matches(needle).count(),
        1,
        "expected exactly one match for {label} in libaom shim"
    );
    text.replacen(needle, replacement, 1)
}

fn write_if_changed(path: &Path, content: &str) {
    if fs::read_to_string(path).ok().as_deref() == Some(content) {
        return;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .unwrap_or_else(|e| panic!("failed to create {}: {e}", parent.display()));
    }
    fs::write(path, content).unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
}

fn cmake_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
