//! Embeds the icon and version information in the Windows executable.

fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    // CARGO_CFG_TARGET_OS names the target; cfg!(windows) here would name the
    // machine that runs the build script.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows();
    }
}

#[cfg(windows)]
fn windows() {
    // GPUI loads the window icon from resource id 1.
    winresource::WindowsResource::new()
        .set_icon_with_id("assets/icon.ico", "1")
        .set("ProductName", "bodywave")
        .set("FileDescription", "bodywave")
        .compile()
        .expect("embed the Windows resources");
}

#[cfg(not(windows))]
fn windows() {}
