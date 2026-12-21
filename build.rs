// Встраивает иконку Windows и пользовательскую иллюстрацию питомца.
// Для питомца поддерживаются assets/furry-transparent.png и frontend/furry.png.
// Цветные варианты берутся из frontend/furry-<цвет>.png (blue, green, red, yellow).
const FURRY_COLORS: [&str; 4] = ["blue", "green", "red", "yellow"];

fn main() {
    for color in FURRY_COLORS {
        println!("cargo:rerun-if-changed=frontend/furry-{color}.png");
    }
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/furry-transparent.png");
    println!("cargo:rerun-if-changed=frontend/furry.png");

    let asset_candidates = [
        std::path::Path::new("assets/furry-transparent.png"),
        std::path::Path::new("frontend/furry.png"),
    ];
    // 1x1 transparent PNG: the feature remains buildable before artwork is supplied.
    const TRANSPARENT_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
        0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
        0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
        0x89, 0x00, 0x00, 0x00, 0x0b, 0x49, 0x44, 0x41,
        0x54, 0x78, 0x9c, 0x63, 0x00, 0x01, 0x00, 0x00,
        0x05, 0x00, 0x01, 0xa5, 0xf6, 0x45, 0x40, 0x00,
        0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae,
        0x42, 0x60, 0x82,
    ];
    let artwork = asset_candidates
        .iter()
        .find_map(|path| {
            std::fs::read(path)
                .ok()
                .filter(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
        })
        .unwrap_or_else(|| TRANSPARENT_PNG.to_vec());
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    // Цветной вариант без файла откатывается на белого фурри — сборка не ломается.
    for color in FURRY_COLORS {
        let path = format!("frontend/furry-{color}.png");
        let bytes = std::fs::read(&path)
            .ok()
            .filter(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n"))
            .unwrap_or_else(|| artwork.clone());
        std::fs::write(out.join(format!("furry-{color}.png")), bytes)
            .expect("write embedded furry color artwork");
    }
    std::fs::write(out.join("furry.png"), artwork).expect("write embedded furry artwork");

    #[cfg(windows)]
    if std::path::Path::new("assets/icon.ico").exists() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=не удалось встроить иконку: {e}");
        }
    }
}
