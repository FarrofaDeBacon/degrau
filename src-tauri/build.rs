fn main() {
    println!("cargo:rerun-if-env-changed=DEGRAU_CHANNEL");
    tauri_build::build();
}
