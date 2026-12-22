use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sanitizer {
    Address,
    Leak,
    Thread,
    Undefined,
}

impl Sanitizer {
    fn detect(target: &str) -> Result<Option<Self>, String> {
        let mut enabled = Vec::new();

        if env::var_os("CARGO_FEATURE_ASAN").is_some() {
            enabled.push(Sanitizer::Address);
        }
        if env::var_os("CARGO_FEATURE_LSAN").is_some() {
            enabled.push(Sanitizer::Leak);
        }
        if env::var_os("CARGO_FEATURE_TSAN").is_some() {
            enabled.push(Sanitizer::Thread);
        }
        if env::var_os("CARGO_FEATURE_UBSAN").is_some() {
            enabled.push(Sanitizer::Undefined);
        }

        if enabled.len() > 1 {
            return Err("more than one sanitizer feature enabled; choose exactly one".to_string());
        }

        let sanitizer = enabled.into_iter().next();

        if let Some(choice) = sanitizer {
            if target.contains("windows-msvc") {
                return Err(format!(
                    "{} sanitizer is not supported on MSVC targets",
                    choice.display_name()
                ));
            }

            if target.contains("apple") && matches!(choice, Sanitizer::Leak) {
                return Err(format!(
                    "{} sanitizer is not available on Apple targets",
                    choice.display_name()
                ));
            }
        }

        Ok(sanitizer)
    }

    fn display_name(self) -> &'static str {
        match self {
            Sanitizer::Address => "AddressSanitizer",
            Sanitizer::Leak => "LeakSanitizer",
            Sanitizer::Thread => "ThreadSanitizer",
            Sanitizer::Undefined => "UndefinedBehaviorSanitizer",
        }
    }

    fn compile_flags(self) -> &'static [&'static str] {
        match self {
            Sanitizer::Address => &["-fsanitize=address", "-fno-omit-frame-pointer"],
            Sanitizer::Leak => &["-fsanitize=leak", "-fno-omit-frame-pointer"],
            Sanitizer::Thread => &["-fsanitize=thread"],
            Sanitizer::Undefined => &["-fsanitize=undefined"],
        }
    }

    fn link_args(self) -> &'static [&'static str] {
        match self {
            Sanitizer::Address => &["-fsanitize=address"],
            Sanitizer::Leak => &["-fsanitize=leak"],
            Sanitizer::Thread => &["-fsanitize=thread"],
            Sanitizer::Undefined => &["-fsanitize=undefined"],
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=ffi/bridge.h");
    println!("cargo:rerun-if-changed=ffi/bridge.cc");
    println!("cargo:rerun-if-changed=ffi/xyb_icc.h");
    println!("cargo:rerun-if-env-changed=JPEGLI_SRC");

    let target = env::var("TARGET").expect("TARGET not set");
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();
    let has_feature = |feat: &str| target_features.split(',').any(|f| f == feat);
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let jpegli_src = resolve_jpegli_source(&manifest_dir);

    if !jpegli_src.join("lib/CMakeLists.txt").is_file() {
        panic!(
            "jpegli-redux sources not found at {}.\nFetch the vendored encoder first:\n\n    git submodule update --init --recursive --depth 1\n",
            jpegli_src.display()
        );
    }

    emit_git_sha_version(&jpegli_src);

    let sanitizer = Sanitizer::detect(&target)
        .unwrap_or_else(|err| panic!("sanitizer configuration error: {err}"));

    if let Some(selected) = sanitizer {
        println!(
            "cargo:warning=Enabling {} instrumentation",
            selected.display_name()
        );
    }

    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let cmake_build_type = if profile == "debug" {
        "Debug"
    } else {
        "Release"
    };

    let is_release = profile != "debug";
    let wants_static_crt = has_feature("crt-static");
    let is_clang_cl = cc::Build::new().get_compiler().is_like_clang_cl();

    // Only the encoder is linked in. Every optional component that would drag
    // in extra third-party sources is disabled explicitly; the fork renamed
    // libjxl's JPEGXL_* options to JPEGLI_*.
    let mut cfg = cmake::Config::new(&jpegli_src);
    cfg.profile(cmake_build_type)
        .define("JPEGLI_ENABLE_TOOLS", "OFF")
        .define("JPEGLI_ENABLE_DEVTOOLS", "OFF")
        .define("JPEGLI_ENABLE_JPEGLI_LIBJPEG", "OFF")
        .define("JPEGLI_INSTALL_JPEGLI_LIBJPEG", "OFF")
        .define("JPEGLI_ENABLE_SJPEG", "OFF")
        .define("JPEGLI_ENABLE_OPENEXR", "OFF")
        .define("JPEGLI_ENABLE_JNI", "OFF")
        .define("JPEGLI_ENABLE_DOXYGEN", "OFF")
        .define("JPEGLI_ENABLE_MANPAGES", "OFF")
        .define("JPEGLI_ENABLE_BENCHMARK", "OFF")
        .define("JPEGLI_ENABLE_FUZZERS", "OFF")
        .define("JPEGLI_ENABLE_SKCMS", "OFF")
        .define("JPEGLI_ENABLE_COVERAGE", "OFF")
        .define("JPEGLI_ENABLE_LTO", "OFF")
        .define("JPEGLI_ENABLE_WASM_THREADS", "OFF")
        .define("JPEGLI_FORCE_SYSTEM_HWY", "OFF")
        .define("JPEGLI_FORCE_SYSTEM_LCMS2", "OFF")
        .define("JPEGLI_FORCE_SYSTEM_GTEST", "OFF")
        .define("JPEGLI_ENABLE_HWY_AVX3", "ON")
        .define("JPEGLI_ENABLE_HWY_AVX3_SPR", "ON")
        .define("JPEGLI_ENABLE_HWY_AVX3_ZEN4", "ON")
        .define("JPEGLI_ENABLE_HWY_SSSE3", "ON")
        .define("JPEGLI_ENABLE_HWY_SVE_256", "ON")
        .define("BUILD_SHARED_LIBS", "OFF")
        .define("BUILD_TESTING", "OFF")
        .define("CMAKE_POLICY_VERSION_MINIMUM", "3.5")
        .build_target("jpegli-static");

    if target_os == "windows" {
        let rt_lib = if wants_static_crt {
            "MultiThreaded"
        } else {
            "MultiThreadedDLL"
        };
        cfg.define("CMAKE_MSVC_RUNTIME_LIBRARY", rt_lib);
        if is_clang_cl {
            // Preinstalled LLVM on Windows runners can trail the MSVC STL version check (STL1000).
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

    if target_arch == "x86_64" && has_feature("avx2") {
        if target.contains("windows-msvc") && !is_clang_cl {
            cfg.cflag("/arch:AVX2");
            cfg.cxxflag("/arch:AVX2");
        } else {
            cfg.cflag("-mavx2");
            cfg.cxxflag("-mavx2");
            for (feat, flag) in [
                ("bmi1", "-mbmi"),
                ("bmi2", "-mbmi2"),
                ("popcnt", "-mpopcnt"),
            ] {
                if has_feature(feat) {
                    cfg.cflag(flag);
                    cfg.cxxflag(flag);
                }
            }
        }
    }

    if let Some(s) = sanitizer {
        apply_sanitizer_to_cmake(&mut cfg, s);
    }

    let dst = cfg.build();

    let build_root = dst.join("build");
    let lib_dir = build_root.join("lib");
    let hwy_dir = build_root.join("third_party/highway");

    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-search=native={}", hwy_dir.display());
    println!("cargo:rustc-link-search=native={}", dst.display());
    if target_os == "windows" {
        println!(
            "cargo:rustc-link-search=native={}",
            lib_dir.join(cmake_build_type).display()
        );
        println!(
            "cargo:rustc-link-search=native={}",
            hwy_dir.join(cmake_build_type).display()
        );
    }

    emit_system_library_hints(&target_os);

    println!("cargo:rustc-link-lib=static=jpegli-static");
    println!("cargo:rustc-link-lib=static=hwy");

    compile_bridge(
        &manifest_dir,
        &jpegli_src,
        &build_root,
        &target,
        &target_arch,
        &target_features,
        is_release,
        is_clang_cl,
        sanitizer,
        wants_static_crt,
    );
}

/// The bridge is compiled against the generated public headers (jpeglib.h from
/// libjpeg-turbo) plus the jpegli source root for lib/jpegli/encode.h.
#[allow(clippy::too_many_arguments)]
fn compile_bridge(
    manifest_dir: &Path,
    jpegli_src: &Path,
    build_root: &Path,
    target: &str,
    target_arch: &str,
    target_features: &str,
    is_release: bool,
    is_clang_cl: bool,
    sanitizer: Option<Sanitizer>,
    wants_static_crt: bool,
) {
    let generated_include = build_root.join("lib/include/jpegli");
    let has_feature = |feat: &str| target_features.split(',').any(|f| f == feat);

    let mut build = cc::Build::new();
    build
        .cpp(true)
        .file(manifest_dir.join("ffi/bridge.cc"))
        // Not part of jpegli-static; the XYB encoder path needs its row transform.
        .file(jpegli_src.join("lib/extras/xyb_transform.cc"))
        .include(manifest_dir.join("ffi"))
        .include(&generated_include)
        .include(jpegli_src)
        .include(jpegli_src.join("third_party/highway"))
        .define("WIN32_LEAN_AND_MEAN", None)
        .define("NOMINMAX", None)
        .flag_if_supported("-std=c++20")
        .flag_if_supported("/std:c++20")
        .flag_if_supported("-Wno-unused-parameter")
        .flag_if_supported("-Wno-unused-variable")
        .flag_if_supported("-Wno-unused-function")
        .flag_if_supported("-Wno-deprecated-declarations");

    if is_release {
        build.define("NDEBUG", None);
    }
    if is_clang_cl {
        build.define("_ALLOW_COMPILER_AND_STL_VERSION_MISMATCH", None);
    }
    if target.contains("windows-msvc") {
        // Off by default there, and bridge.cc catches std::bad_alloc.
        build.flag("/EHsc");
    }

    if target_arch == "x86_64" && has_feature("avx2") {
        if target.contains("windows-msvc") && !is_clang_cl {
            build.flag("/arch:AVX2");
        } else {
            build.flag("-mavx2");
            for (feat, flag) in [
                ("bmi1", "-mbmi"),
                ("bmi2", "-mbmi2"),
                ("popcnt", "-mpopcnt"),
            ] {
                if has_feature(feat) {
                    build.flag(flag);
                }
            }
        }
    }

    // Force static or dynamic CRT linkage based on Rust's own settings.
    if wants_static_crt {
        build.flag_if_supported("/MT");
    } else {
        build.flag_if_supported("/MD");
    }

    if let Some(disabled) = hwy_disabled_targets_from_cache(build_root) {
        build.define("HWY_DISABLED_TARGETS", Some(disabled.as_str()));
    }

    if let Some(s) = sanitizer {
        apply_sanitizer_to_cc(&mut build, s);
    }

    build.compile("lukisan_jpegli_bridge");
}

/// Mirror the `HWY_DISABLED_TARGETS` mask CMake computed for `jpegli-static` and
/// `hwy` so `xyb_transform.cc` compiles the same Highway target set.
fn hwy_disabled_targets_from_cache(build_root: &Path) -> Option<String> {
    let cache = std::fs::read_to_string(build_root.join("CMakeCache.txt")).ok()?;
    let mut disabled = Vec::new();
    for line in cache.lines() {
        let Some(rest) = line.strip_prefix("JPEGLI_ENABLE_HWY_") else {
            continue;
        };
        let Some((name, value)) = rest.split_once(":BOOL=") else {
            continue;
        };
        if matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "no" | "false" | "n" | "ignore" | "notfound" | ""
        ) {
            disabled.push(format!("HWY_{name}"));
        }
    }
    if disabled.is_empty() {
        None
    } else {
        Some(format!("({})", disabled.join("|")))
    }
}

fn emit_system_library_hints(target_os: &str) {
    if target_os == "macos" {
        println!("cargo:rustc-link-lib=c++");
    } else if target_os == "linux" {
        println!("cargo:rustc-link-lib=stdc++");
    }

    if target_os == "windows"
        && let Ok(root) = env::var("VCPKG_ROOT")
    {
        let triplet = env::var("VCPKG_DEFAULT_TRIPLET").unwrap_or("x64-windows-static".to_string());
        let lib_path = PathBuf::from(root)
            .join("installed")
            .join(triplet)
            .join("lib");
        println!("cargo:rustc-link-search=native={}", lib_path.display());
    }
}

fn apply_sanitizer_to_cmake(cfg: &mut cmake::Config, sanitizer: Sanitizer) {
    for flag in sanitizer.compile_flags() {
        cfg.cflag(flag);
        cfg.cxxflag(flag);
    }

    let link_flags = sanitizer.link_args();
    if !link_flags.is_empty() {
        let joined = link_flags.join(" ");
        cfg.define("CMAKE_EXE_LINKER_FLAGS", &joined);
        cfg.define("CMAKE_SHARED_LINKER_FLAGS", &joined);
        cfg.define("CMAKE_MODULE_LINKER_FLAGS", &joined);
    }
}

fn apply_sanitizer_to_cc(build: &mut cc::Build, sanitizer: Sanitizer) {
    for flag in sanitizer.compile_flags() {
        build.flag(flag);
    }
}

fn has_cmake_generator(target: &str) -> bool {
    let target_u = target.replace('-', "_");
    env::var_os(format!("CMAKE_GENERATOR_{target}")).is_some()
        || env::var_os(format!("CMAKE_GENERATOR_{target_u}")).is_some()
        || env::var_os("CMAKE_GENERATOR").is_some()
}

fn has_ninja() -> bool {
    Command::new("ninja")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

fn resolve_jpegli_source(manifest_dir: &Path) -> PathBuf {
    if let Some(explicit) = env::var_os("JPEGLI_SRC") {
        return PathBuf::from(explicit);
    }

    manifest_dir.join("../../third_party/jpegli-redux")
}

fn emit_git_sha_version(jpegli_src: &Path) {
    if !jpegli_src.join(".git").exists() {
        return;
    }

    let output = Command::new("git")
        .arg("-C")
        .arg(jpegli_src)
        .arg("rev-parse")
        .arg("HEAD")
        .output();

    if let Ok(output) = output
        && output.status.success()
        && let Ok(sha) = String::from_utf8(output.stdout)
    {
        println!("cargo:rustc-env=LUKISAN_JPEGLI_GIT_SHA={}", sha.trim());
    }
}
