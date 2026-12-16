use voice_bridge::theme::{self, Color};

#[test]
fn tokens_match_black_oranje_tokens_json() {
    // значения — дословно из styles/black-oranje/tokens/tokens.json
    let expected = [
        (theme::BG, "#0f0f10"),
        (theme::SURFACE, "#1c1c1e"),
        (theme::SURFACE_2, "#2c2c2e"),
        (theme::SURFACE_3, "#3a3a3c"),
        (theme::LINE, "#38383a"),
        (theme::INK, "#f5f5f7"),
        (theme::INK_2, "#a1a1a6"),
        (theme::ACCENT, "#ff7a1a"),
        (theme::DANGER, "#ff6b61"),
        (theme::SUCCESS, "#3dd16a"),
    ];
    for (color, hex) in expected {
        let n = u32::from_str_radix(&hex[1..], 16).unwrap();
        assert_eq!(
            color,
            Color::rgb((n >> 16) as u8, (n >> 8) as u8, n as u8),
            "{hex}"
        );
    }
    assert_eq!(theme::DURATION_APPEAR, 320);
    assert_eq!(theme::DURATION_HOVER, 140);
    assert_eq!(theme::RADIUS_SM, 6);
    assert_eq!(theme::RADIUS_MD, 10);
    assert_eq!(theme::MENU_ITEM_HEIGHT, 30);
    // чернила шеврона на сетке значка 24: x 9–15
    assert_eq!(
        (
            theme::MENU_ARROW_GRID,
            theme::MENU_ARROW_INK_LEFT,
            theme::MENU_ARROW_INK_RIGHT
        ),
        (24, 9, 15)
    );
}

#[test]
fn easing_ends_fixed_and_ease_out_is_front_loaded() {
    assert!(theme::ease_out(0.0).abs() < 1e-4);
    assert!((theme::ease_out(1.0) - 1.0).abs() < 1e-4);
    // cubic-bezier(.5, 1, .89, 1) в t = 0.5 даёт 0.7487 (посчитано отдельно, бисекцией)
    let mid = theme::ease_out(0.5);
    assert!((mid - 0.7487).abs() < 0.005, "ease_out(0.5) = {mid}");
    // ease-in-out симметрична
    let half = theme::ease_in_out(0.5);
    assert!((half - 0.5).abs() < 0.01, "ease_in_out(0.5) = {half}");
    assert!(theme::ease_in_out(0.25) < 0.25);
}

fn rust_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn colors_are_defined_only_in_theme() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut offenders = Vec::new();
    for file in files {
        if file.starts_with(src.join("theme")) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let hex_literal = text
            .as_bytes()
            .windows(7)
            .any(|w| w[0] == b'#' && w[1..].iter().all(u8::is_ascii_hexdigit));
        if text.contains("Color::rgb") || hex_literal {
            offenders.push(file.display().to_string());
        }
    }
    assert!(offenders.is_empty(), "цвета вне theme: {offenders:?}");
}
