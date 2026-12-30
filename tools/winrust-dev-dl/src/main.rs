#![windows_subsystem = "windows"]
//! Offline build: developer download helper is disabled.
fn main() {
    eprintln!("Offline build: developer downloads are disabled");
    std::process::exit(1);
}
