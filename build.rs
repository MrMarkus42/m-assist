#[cfg(windows)]
fn build_windows() {
    let file = "src/platform/windows.cc";
    let file2 = "src/platform/windows_delete_test_cert.cc";
    let mut build = cc::Build::new();
    if !cfg!(feature = "flutter") {
        build.cpp(true).std("c++17").define("RUSTDESK_SCITER", None);
        println!("cargo:rerun-if-changed=flutter/windows/runner/service_control.h");
    }
    build.file(file).file(file2).compile("windows");
    println!("cargo:rustc-link-lib=WtsApi32");
    println!("cargo:rerun-if-changed={}", file);
    println!("cargo:rerun-if-changed={}", file2);
}

#[cfg(target_os = "macos")]
fn build_mac() {
    let file = "src/platform/macos.mm";
    let mut b = cc::Build::new();
    if let Ok(os_version::OsVersion::MacOS(v)) = os_version::detect() {
        let v = v.version;
        if v.contains("10.14") {
            b.flag("-DNO_InputMonitoringAuthStatus=1");
        }
    }
    b.flag("-std=c++17").file(file).compile("macos");
    println!("cargo:rerun-if-changed={}", file);
}

#[cfg(all(windows, feature = "inline"))]
fn build_manifest() {
    use std::io::Write;
    if std::env::var("PROFILE").unwrap() == "release" {
        let mut res = winres::WindowsResource::new();
        res.set_icon("res/icon.ico")
            .set_language(winapi::um::winnt::MAKELANGID(
                winapi::um::winnt::LANG_ENGLISH,
                winapi::um::winnt::SUBLANG_ENGLISH_US,
            ))
            .set_manifest_file("res/manifest.xml");
        match res.compile() {
            Err(e) => {
                write!(std::io::stderr(), "{}", e).unwrap();
                std::process::exit(1);
            }
            Ok(_) => {}
        }
    }
}

// bionic only exports getifaddrs()/freeifaddrs() from API 24, while the jniLibs
// are built against the API 21 sysroot (flutter/ndk_*.sh). webrtc-util calls
// them, so without this the android link fails on undefined symbols.
fn build_android_ifaddrs() {
    let file = "src/platform/android_ifaddrs.c";
    cc::Build::new().file(file).compile("android_ifaddrs");
    println!("cargo:rerun-if-changed={}", file);
}

fn install_android_deps() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target_os != "android" {
        return;
    }
    let mut target_arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    if target_arch == "x86_64" {
        target_arch = "x64".to_owned();
    } else if target_arch == "x86" {
        target_arch = "x86".to_owned();
    } else if target_arch == "aarch64" {
        target_arch = "arm64".to_owned();
    } else {
        target_arch = "arm".to_owned();
    }
    let target = format!("{}-android", target_arch);
    let vcpkg_root = std::env::var("VCPKG_ROOT").unwrap();
    let mut path: std::path::PathBuf = vcpkg_root.into();
    if let Ok(vcpkg_root) = std::env::var("VCPKG_INSTALLED_ROOT") {
        path = vcpkg_root.into();
    } else {
        path.push("installed");
    }
    path.push(target);
    println!(
        "cargo:rustc-link-search={}",
        path.join("lib").to_str().unwrap()
    );
    println!("cargo:rustc-link-lib=ndk_compat");
    println!("cargo:rustc-link-lib=c++");
    println!("cargo:rustc-link-lib=OpenSLES");
}

/// M-Assist: check the build-time server values. A built-in server without a
/// valid public key would let clients talk to a server they cannot verify,
/// so such a build must fail. Only public values are allowed here.
fn check_m_assist_env() {
    for k in [
        "MASSIST_RENDEZVOUS_SERVER",
        "MASSIST_RELAY_SERVER",
        "MASSIST_API_SERVER",
        "MASSIST_PUB_KEY",
        "MASSIST_UPDATE_PUB_KEY",
    ] {
        println!("cargo:rerun-if-env-changed={k}");
    }
    let get = |k: &str| std::env::var(k).unwrap_or_default().trim().to_owned();
    let b64 = |c: char| c.is_ascii_alphanumeric() || c == '+' || c == '/';
    // A minisign public key line: base64 of "Ed" + 8-byte key id + 32-byte key
    // = 42 bytes = 56 characters, always starting with "RW".
    let update_key = get("MASSIST_UPDATE_PUB_KEY");
    if update_key.is_empty() {
        println!("cargo:warning=M-Assist: no update key (MASSIST_UPDATE_PUB_KEY not set), updates are off");
    } else if !(update_key.len() == 56 && update_key.starts_with("RW") && update_key.chars().all(b64)) {
        panic!("M-Assist: MASSIST_UPDATE_PUB_KEY must be the second line of the minisign .pub file");
    }
    let server = get("MASSIST_RENDEZVOUS_SERVER");
    if server.is_empty() {
        println!("cargo:warning=M-Assist: no built-in server (MASSIST_RENDEZVOUS_SERVER not set)");
        return;
    }
    let key = get("MASSIST_PUB_KEY");
    // An ed25519 public key in base64 is 44 characters ending in one '='.
    let valid = key.len() == 44 && key.ends_with('=') && key[..43].chars().all(b64);
    if !valid {
        panic!("M-Assist: MASSIST_PUB_KEY must be the server's public key (44 base64 characters)");
    }
    for k in ["MASSIST_RELAY_SERVER", "MASSIST_API_SERVER"] {
        if get(k).is_empty() {
            panic!("M-Assist: {k} must be set together with MASSIST_RENDEZVOUS_SERVER");
        }
    }
    if !get("MASSIST_API_SERVER").starts_with("https://") {
        panic!("M-Assist: MASSIST_API_SERVER must use https://");
    }
}

fn main() {
    check_m_assist_env();
    hbb_common::gen_version();
    install_android_deps();
    #[cfg(all(windows, feature = "inline"))]
    build_manifest();
    #[cfg(windows)]
    build_windows();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target_os == "macos" {
        #[cfg(target_os = "macos")]
        build_mac();
        println!("cargo:rustc-link-lib=framework=ApplicationServices");
    }
    if target_os == "android" {
        build_android_ifaddrs();
    }
    println!("cargo:rerun-if-changed=build.rs");
}
