//! Windows only: embed the app icon and version info into `cadcraft.exe`. Elsewhere a no-op.
//!
//! The build channel comes from `CADCRAFT_BUILD_CHANNEL`: `nightly-v1` compiles a Nightly build
//! with its own icon and version, `stable`/unset is the stable build, and anything else is refused
//! rather than silently producing a stable binary with a nightly name.

#[path = "src/build_channel.rs"]
mod build_channel;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/build_channel.rs");
    println!("cargo:rerun-if-changed=../../assets/app-icon/cadcraft.ico");
    println!("cargo:rerun-if-changed=../../assets/app-icon/cadcraft-nightly.ico");
    println!("cargo:rerun-if-env-changed=CADCRAFT_REQUIRE_WINRES");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BRAND_NAME");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BRAND_PUBLISHER");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_CHANNEL");
    println!("cargo:rerun-if-env-changed=CADCRAFT_VERSION");
    println!("cargo:rerun-if-env-changed=CADCRAFT_BUILD_LABEL");
    println!("cargo:rustc-check-cfg=cfg(cadcraft_nightly_v1)");
    let nightly = match std::env::var("CADCRAFT_BUILD_CHANNEL").as_deref() {
        Ok("nightly-v1") => {
            println!("cargo:rustc-cfg=cadcraft_nightly_v1");
            true
        }
        // An empty value (an unset CI input) means the default stable build.
        Ok("stable" | "") | Err(std::env::VarError::NotPresent) => false,
        _ => {
            eprintln!("unsupported CADCRAFT_BUILD_CHANNEL (expected stable or nightly-v1)");
            std::process::exit(1);
        }
    };
    // The version the build reports: the prepared feed identity for a nightly (refused when it is
    // missing or is not a nightly identity), the crate version otherwise, followed by
    // `+<label>` when a downstream build sets CADCRAFT_BUILD_LABEL.
    let crate_version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let feed_identity = std::env::var("CADCRAFT_VERSION").ok();
    let label = std::env::var("CADCRAFT_BUILD_LABEL").ok();
    let built_version = match build_channel::built_version(nightly, &crate_version, feed_identity.as_deref(), label.as_deref()) {
        Ok(version) => version,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    println!("cargo:rustc-env=CADCRAFT_BUILT_VERSION={built_version}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon(build_channel::windows_icon_path(nightly));
    let brand = std::env::var("CADCRAFT_BRAND_NAME").ok().filter(|s| !s.is_empty());
    let publisher = std::env::var("CADCRAFT_BRAND_PUBLISHER").ok().filter(|s| !s.is_empty());
    let product = match &brand {
        Some(name) => name.clone(),
        None if nightly => "CADCraft Nightly".into(),
        None => "CADCraft".into(),
    };
    let description = match &brand {
        Some(name) => format!("{name} (based on CADCraft)"),
        None if nightly => "CADCraft Nightly computer-aided design".into(),
        None => "CADCraft computer-aided design".into(),
    };
    let company = publisher.clone().unwrap_or_else(|| "Learning Machines LLC".into());
    let copyright = match &publisher {
        Some(p) => format!("Copyright (c) 2026 ArtCraft Team and the CADCraft contributors; modifications (c) 2026 {p}. MIT OR Apache-2.0."),
        None => "Copyright (c) 2026 ArtCraft Team and the CADCraft contributors. MIT OR Apache-2.0.".into(),
    };
    res.set("ProductName", &product)
        .set("FileDescription", &description)
        .set("CompanyName", &company)
        .set("LegalCopyright", &copyright)
        .set("OriginalFilename", "cadcraft.exe")
        .set("InternalName", "cadcraft");
    // A rebranded build's own version (CADCraft's plus the publisher's revision, 0.22.1.1).
    println!("cargo:rerun-if-env-changed=CADCRAFT_BRAND_VERSION");
    let brand_version = std::env::var("CADCRAFT_BRAND_VERSION").ok().filter(|v| !v.is_empty());
    if nightly {
        // The Launcher verifies the PE ProductVersion against the exact feed identity, not FileVersion.
        res.set("ProductVersion", &built_version);
    } else if let Some(v) = brand_version {
        res.set("FileVersion", &v).set("ProductVersion", &v);
        let n: Vec<u64> = v.split('.').map(|p| p.parse().unwrap_or(0)).chain(std::iter::repeat(0)).take(4).collect();
        let packed = (n[0] << 48) | (n[1] << 32) | (n[2] << 16) | n[3];
        res.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
    }
    if let Err(e) = res.compile() {
        if std::env::var_os("CADCRAFT_REQUIRE_WINRES").is_some() {
            eprintln!("embedding Windows resources failed: {e}");
            std::process::exit(1);
        }
        println!("cargo:warning=cadcraft.exe built without icon/version resources: {e}");
    }
}
