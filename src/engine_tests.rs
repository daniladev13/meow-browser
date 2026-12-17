// Use Cargo's compiled binary for subprocess tests. Keep the full native module graph.
include!("modules.rs");
const _: fn(&eframe::CreationContext<'_>) -> ui::App = ui::App::new;
const _: fn() -> Result<(), String> = javascript::worker;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const _: fn() -> bool = javascript::sandbox::probe;
