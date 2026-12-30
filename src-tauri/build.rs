fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    println!("cargo:rerun-if-changed=icons/32x32.png");
    #[cfg(feature = "slint-ui")]
    {
        println!("cargo:rerun-if-changed=ui");
        slint_build::compile("ui/MainWindow.slint").expect("Slint UI compilation failed");
    }
    tauri_build::build();
}
