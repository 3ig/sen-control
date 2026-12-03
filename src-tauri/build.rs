fn main() {
    // macOS kills any process that touches Bluetooth without
    // NSBluetoothAlwaysUsageDescription. Tauri embeds Info.plist into the app;
    // embed it into examples (e.g. `live_probe`) too.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let plist = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Info.plist");
        println!(
            "cargo:rustc-link-arg-examples=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            plist.display()
        );
    }
    tauri_build::build()
}
