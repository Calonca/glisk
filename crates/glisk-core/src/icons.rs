//! The icons a widget can name: a small fixed set, drawn by every target from this one table
//! (24×24, 2 px round strokes; Herdr gets them as SVG files written by `glisk icons DIR`,
//! the web inline, a terminal as one character). Drawn for this project, not taken from a set.

/// (name, SVG path data, terminal character)
pub const ICONS: [(&str, &str, &str); 41] = [
    ("home", "M3 11 12 4l9 7M5 10v10h14V10M10 20v-6h4v6", "⌂"),
    ("pin", "M12 21s-7-6.2-7-11a7 7 0 0 1 14 0c0 4.8-7 11-7 11zM12 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z", "⌖"),
    ("euro", "M18 6.5A7 7 0 1 0 18 17.5M4 10h10M4 14h10", "€"),
    ("area", "M4 4h16v16H4zM8 16l8-8M12 8h4v4", "▢"),
    ("bed", "M3 19V6M3 15h18v4M21 15v-2a3 3 0 0 0-3-3h-7v5M7 12.5a2 2 0 1 0 0-4 2 2 0 0 0 0 4z", "▭"),
    ("sofa", "M5 11V8a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3M3 11h4v4h10v-4h4v7H3zM6 18v2M18 18v2", "▬"),
    ("bolt", "M13 3 5 14h6l-1 7 8-11h-6z", "ϟ"),
    ("lift", "M5 3h14v18H5zM9 9l3-3 3 3M9 15l3 3 3-3", "⇅"),
    ("snow", "M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9M9.5 4.5 12 7l2.5-2.5M9.5 19.5 12 17l2.5 2.5", "❄"),
    ("sun", "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4", "☀"),
    ("balcony", "M3 12h18M5 12v8M9 12v8M15 12v8M19 12v8M3 20h18M8 12V5h8v7", "▥"),
    ("heat", "M12 21a6 6 0 0 0 6-6c0-4-3-6-4-10-2 2-3 4-3 6-1-1-2-2-2-3-2 2-3 4-3 7a6 6 0 0 0 6 6z", "♨"),
    ("washer", "M5 3h14v18H5zM5 7h14M12 18a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM8 5h.01", "◎"),
    ("wifi", "M2 9a15 15 0 0 1 20 0M5 12.5a10 10 0 0 1 14 0M8.5 16a5 5 0 0 1 7 0M12 19.5h.01", "≋"),
    ("pet", "M12 20c-3 0-5-1.5-5-3.5S9.5 12 12 12s5 2.5 5 4.5-2 3.5-5 3.5zM6 11a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM18 11a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM9.5 7a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM14.5 7a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z", "❀"),
    ("train", "M7 3h10a3 3 0 0 1 3 3v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a3 3 0 0 1 3-3zM4 11h16M8 17l-2 4M16 17l2 4M8 14h.01M16 14h.01", "Ⓜ"),
    ("walk", "M13 4.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM9 21l2.5-6 2.5 2.5V21M11.5 15 11 10l3-2 1.5 3.5L19 13M11 10l-3 2v3", "⚲"),
    ("clock", "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2", "◷"),
    ("calendar", "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5", "▦"),
    ("check", "M5 12l5 5 9-10", "✓"),
    // a status stamp's mark: `chip "Near the limit" warn icon=dot` (two rings and a point that the
    // 2 px stroke fills into one disc, 11 of 24 wide)
    ("dot", "M12 16.5a4.5 4.5 0 1 0 0-9 4.5 4.5 0 0 0 0 9zM12 14.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM12 12h.01", "●"),
    ("cross", "M6 6l12 12M18 6 6 18", "✗"),
    ("star", "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z", "★"),
    ("heart", "M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z", "♥"),
    ("info", "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v6M12 7.5h.01", "ℹ"),
    ("warn", "M12 3 2 20h20zM12 10v4M12 17h.01", "⚠"),
    ("user", "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0", "☺"),
    ("up", "M12 19V5M5 12l7-7 7 7", "↑"),
    ("down", "M12 5v14M5 12l7 7 7-7", "↓"),
    ("left", "M15 6l-6 6 6 6", "‹"),
    ("right", "M9 6l6 6-6 6", "›"),
    ("link", "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1", "⛓"),
    ("image", "M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15.5 9.5h.01", "▨"),
    ("key", "M8 21a4 4 0 1 1 0-8 4 4 0 0 1 0 8zM10.8 14.2 20 5M16 9l3 3M18 7l2 2", "⚷"),
    ("car", "M5 16V11l2-5h10l2 5v5M3 16h18v3H3zM7 13h.01M17 13h.01M7 19v2M17 19v2", "⛍"),
    // a player's: a button labelled with one of their characters is drawn as the icon in Herdr
    ("play", "M8 5.5v13l10-6.5z", "▶"),
    ("pause", "M8.5 5.5v13M15.5 5.5v13", "⏸"),
    ("prev", "M18 6v12l-9-6zM6 6v12", "⏮"),
    ("next", "M6 6v12l9-6zM18 6v12", "⏭"),
    ("shuffle", "M3 7h3c2 0 3 1 4 2.5l4 5c1 1.5 2 2.5 4 2.5h3M18 14l3 3-3 3M3 17h3c1.5 0 2.5-.6 3.3-1.5M14.7 8.5C15.5 7.6 16.5 7 18 7h3M18 4l3 3-3 3", "⇄"),
    ("repeat", "M4 11V9a3 3 0 0 1 3-3h13M17 3l3 3-3 3M20 13v2a3 3 0 0 1-3 3H4M7 21l-3-3 3-3", "↻"),
];

pub fn exists(name: &str) -> bool {
    ICONS.iter().any(|i| i.0 == name)
}

pub fn names() -> String {
    ICONS.iter().map(|i| i.0).collect::<Vec<_>>().join(", ")
}

pub fn glyph(name: &str) -> &'static str {
    ICONS.iter().find(|i| i.0 == name).map_or("•", |i| i.2)
}

/// The icon as an SVG document (stroke only; the target colours it).
pub fn svg(name: &str, size: Option<f64>, color: &str) -> Option<String> {
    let (_, d, _) = ICONS.iter().find(|i| i.0 == name)?;
    let sz = size.map_or(String::new(), |s| format!(" width=\"{0}\" height=\"{0}\"", crate::json::fmt_num(s)));
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"{sz} fill=\"none\" stroke=\"{color}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{d}\"/></svg>"
    ))
}
