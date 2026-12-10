fn main() {
    // Pfad und Version der einzubettenden KiCadEngineeringDesktop.exe (setzt build_setup.cmd)
    println!("cargo:rerun-if-env-changed=KED_APP_EXE");
    println!("cargo:rerun-if-env-changed=KED_APP_VERSION");
    tauri_build::build()
}
