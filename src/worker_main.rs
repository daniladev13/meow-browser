#![allow(dead_code)]
mod adblock;
mod css;
mod html;
mod javascript;
mod net;
mod render;
fn main() {
    std::process::exit(if javascript::worker().is_ok() { 0 } else { 2 });
}
