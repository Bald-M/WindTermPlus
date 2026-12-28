//! Embed the icon and version information in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/windows/WindTermPlus.ico");
    println!("cargo:rerun-if-changed=assets/windows/app.rc");
    let part = |name: &str| std::env::var(format!("CARGO_PKG_VERSION_{name}")).unwrap();
    let (major, minor, patch) = (part("MAJOR"), part("MINOR"), part("PATCH"));
    embed_resource::compile(
        "assets/windows/app.rc",
        [
            format!("VERSION_NUMBERS={major},{minor},{patch},0"),
            format!("VERSION_TEXT=\"{major}.{minor}.{patch}\""),
        ],
    )
    .manifest_optional()
    .unwrap();
}
