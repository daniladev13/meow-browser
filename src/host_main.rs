#![allow(dead_code)]
include!("modules.rs");
fn main() {
    match std::env::args_os().nth(1).as_deref().and_then(|s|s.to_str()) {
        Some("--meow-js-worker") => std::process::exit(if javascript::worker().is_ok() { 0 } else { 2 }),
        Some("--meow-engine-host") => std::process::exit(if ui::bridge::run().is_ok() { 0 } else { 3 }),
        _ => std::process::exit(64),
    }
}
