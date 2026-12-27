//! Native executable resources, and the notes of this release for the About window. Never downloads,
//! scans or touches profile data, and never asks Git.
#[cfg(feature = "desktop")]
#[path = "desktop/changelog.rs"]
mod changelog;
#[cfg(feature = "desktop")]
#[path = "desktop/release_notes.rs"]
mod release_notes;

/// Bundles the notes of the version being built and nothing else of the changelog. Without them the
/// app is complete, and About says that there are none.
#[cfg(feature = "desktop")]
fn bundle_release_notes() {
    println!("cargo:rerun-if-changed=CHANGELOG.md");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo names the version");
    let release = std::fs::read_to_string("CHANGELOG.md")
        .ok()
        .and_then(|changelog| changelog::release(&changelog, &version));
    if release.is_none() {
        println!("cargo:warning=CHANGELOG.md has no notes under '## [{version}] - YYYY-MM-DD'");
    }
    let folder = std::env::var_os("OUT_DIR").expect("Cargo names the output folder");
    let payload = serde_json::to_vec(&release).expect("Release notes are plain JSON");
    std::fs::write(
        std::path::Path::new(&folder).join("release-notes.json"),
        payload,
    )
    .expect("The output folder can be written");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "desktop")]
    bundle_release_notes();
    println!("cargo:rerun-if-changed=assets/icons/huda.ico");
    println!("cargo:rerun-if-changed=packaging/windows/app.manifest");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icons/huda.ico");
        // Task Manager and the Start menu show FileDescription as the app's name.
        resource.set("ProductName", "Huda");
        resource.set("FileDescription", "Huda");
        resource.set("Comments", env!("CARGO_PKG_DESCRIPTION"));
        resource.set(
            "LegalCopyright",
            "Copyright (c) DevSolux (www.devsolux.com)",
        );
        resource.set("CompanyName", "DevSolux");
        resource.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource.set("FileVersion", env!("CARGO_PKG_VERSION"));
        resource.set_manifest_file("packaging/windows/app.manifest");
        resource
            .compile()
            .expect("Windows resources require the native Windows SDK resource compiler");
    }
}
