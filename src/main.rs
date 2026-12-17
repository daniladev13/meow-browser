// Не показывать консоль в release-сборке на Windows
#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

#[cfg(not(test))]
include!("modules.rs");

#[cfg(not(test))]
fn main() -> eframe::Result {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--meow-sandbox-probe")) {
        std::process::exit(if javascript::sandbox::probe() { 0 } else { 1 })
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--meow-js-worker")) {
        std::process::exit(if javascript::worker().is_ok() { 0 } else { 2 });
    }
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--meow-engine-host")) {
        std::process::exit(if ui::bridge::run().is_ok() { 0 } else { 3 });
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/meow.png"))
        .expect("bundled logo");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_title("MeowBrowser")
            .with_inner_size([1100.0, 750.0]),
        ..Default::default()
    };
    eframe::run_native(
        "MeowBrowser",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(cc)))),
    )
}
