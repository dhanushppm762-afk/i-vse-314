#![windows_subsystem = "windows"]
#[cfg(not(windows))]
compile_error!("Build for Windows: cargo build --release --target x86_64-pc-windows-gnu");

mod film;
mod font;
mod gfx;
mod install;
mod jpeg;
mod shapes;
mod ui;
mod win;

fn main() {
    win::run();
}
