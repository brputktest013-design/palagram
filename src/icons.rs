use leptos::prelude::*;

use crate::model::rank_color;

/// SVG-иконки Palagram. Возвращает готовый `<svg>`.
pub fn icon(name: &str, size: u32, filled: bool) -> AnyView {
    let d = match name {
        "back" => "M15 5l-7 7 7 7",
        "prev" => "M19 12H5M11 6l-6 6 6 6",
        "next" => "M5 12h14M13 6l6 6-6 6",
        "send" => "M22 2L11 13M22 2l-7 20-4-9-9-4z",
        "clip" => "M21 11l-9 9a5 5 0 01-7-7l9-9a3.5 3.5 0 015 5l-9 9a2 2 0 01-3-3l8-8",
        "mic" => "M12 3a3 3 0 00-3 3v6a3 3 0 006 0V6a3 3 0 00-3-3zM5 11a7 7 0 0014 0M12 18v3",
        "heart" => "M12 20s-7-4.5-7-10a4 4 0 017-2.5A4 4 0 0119 10c0 5.5-7 10-7 10z",
        "repost" => "M17 2l4 4-4 4M3 11V9a3 3 0 013-3h15M7 22l-4-4 4-4M21 13v2a3 3 0 01-3 3H3",
        "reply" => "M21 12a8 8 0 01-11.5 7.2L3 21l1.8-5.5A8 8 0 1121 12z",
        "bm" => "M6 3h12v18l-6-4-6 4z",
        "search" => "M11 4a7 7 0 100 14 7 7 0 000-14zM21 21l-5-5",
        "share" => "M4 12v7h16v-7M12 3v12M8 7l4-4 4 4",
        "chat" => "M21 12a8 8 0 01-11.5 7.2L3 21l1.8-5.5A8 8 0 1121 12z",
        "feed" => "M4 6h16M4 12h16M4 18h10",
        "user" => "M20 21a8 8 0 00-16 0M12 11a4 4 0 100-8 4 4 0 000 8z",
        "gear" => "M12 15a3 3 0 100-6 3 3 0 000 6zM4 12h2M18 12h2M12 4v2M12 18v2M6.3 6.3l1.4 1.4M16.3 16.3l1.4 1.4M17.7 6.3l-1.4 1.4M7.7 16.3l-1.4 1.4",
        "smile" => "M12 22a10 10 0 100-20 10 10 0 000 20zM8 14s1.5 2 4 2 4-2 4-2M9 9h.01M15 9h.01",
        "pencil" => "M12 20h9M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z",
        "copy" => "M9 9h11v11H9zM5 15V4h11",
        "more" => "M12 5h.01M12 12h.01M12 19h.01",
        "eye" => "M1 12s4-8 11-8 11 8 11 8-4 8-11 8S1 12 1 12zM12 15a3 3 0 100-6 3 3 0 000 6z",
        "cal" => "M3 5h18v16H3zM3 10h18M8 3v4M16 3v4",
        "pin" => "M12 17v5M5 3h14l-2 8 3 4H4l3-4z",
        "trash" => "M4 7h16M9 7V4h6v3M6 7l1 14h10l1-14",
        "x" => "M6 6l12 12M18 6L6 18",
        "lock" => "M6 11h12v10H6zM8 11V7a4 4 0 018 0v4",
        "fwd" => "M15 5l6 6-6 6M21 11H9a6 6 0 00-6 6v1",
        "block" => "M12 22a10 10 0 100-20 10 10 0 000 20zM5 5l14 14",
        "bell" => "M6 8a6 6 0 0112 0c0 7 3 9 3 9H3s3-2 3-9zM10 21a2 2 0 004 0",
        "users" => "M16 21v-2a4 4 0 00-4-4H6a4 4 0 00-4 4v2M9 11a4 4 0 100-8 4 4 0 000 8zM22 21v-2a4 4 0 00-3-3.9M16 3.1a4 4 0 010 7.8",
        "plus" => "M12 5v14M5 12h14",
        "bot" => "M12 3v3M6 8h12a2 2 0 012 2v8a2 2 0 01-2 2H6a2 2 0 01-2-2v-8a2 2 0 012-2zM9 13h.01M15 13h.01M9 17h6",
        "mega" => "M3 11v3l14 5V6zM17 9a3 3 0 010 6M7 15l1 5",
        "photo" => "M3 5h18v14H3zM8 11a1.5 1.5 0 100-3 1.5 1.5 0 000 3zM21 16l-5-5-9 8",
        "video" => "M3 7h13v10H3zM16 10l5-3v10l-5-3",
        "music" => "M9 18V5l10-2v13M9 18a3 3 0 11-3-3 3 3 0 013 3zM19 16a3 3 0 11-3-3 3 3 0 013 3z",
        "check" => "M4 12l5 5L20 6",
        "dev" => "M8 6l-6 6 6 6M16 6l6 6-6 6",
        "star" => "M12 2l3 6.5 7 .8-5.2 4.8 1.4 7L12 17.6 5.8 21l1.4-7L2 9.3l7-.8z",
        "key" => "M14 7a4 4 0 11-3 6l-1 1v2H8v2H4v-4l6-6a4 4 0 014-1z",
        "lang" => "M12 22a10 10 0 100-20 10 10 0 000 20zM2 12h20M12 2c3 3 4 6 4 10s-1 7-4 10c-3-3-4-6-4-10s1-7 4-10z",
        "spark" => "M12 2l2 7 7 2-7 2-2 7-2-7-7-2 7-2z",
        "play" => "M7 5l12 7-12 7z",
        "pause" => "M8 5v14M16 5v14",
        "download" => "M12 3v12M7 11l5 5 5-5M4 21h16",
        "file" => "M6 2h8l4 4v16H6zM14 2v5h5",
        "circle" => "M12 3a9 9 0 100 18 9 9 0 000-18zM10 9l6 3-6 3z",
        "expand" => "M8 3H3v5M16 3h5v5M8 21H3v-5M16 21h5v-5",
        "sliders" => "M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0M14 4v4M10 10v4M18 16v4",
        "shield" => "M12 3l7 3v6c0 4-3 7-7 9-4-2-7-5-7-9V6z",
        "paint" => "M12 3a9 9 0 00-1 17.9c1.7.2 2.2-1.3 1.4-2.2-.9-1.1 0-2.7 1.5-2.7H16a5 5 0 004-4.4A9 9 0 0012 3zM7.5 11.5h.01M10 7.5h.01M14.5 7.5h.01M17.5 10.5h.01",
        "database" => "M4 6c0-2 16-2 16 0s-16 2-16 0zM4 6v6c0 2 16 2 16 0V6M4 12v6c0 2 16 2 16 0v-6",
        "info" => "M12 22a10 10 0 100-20 10 10 0 000 20zM12 11v6M12 8h.01",
        "zap" => "M13 2L3 14h9l-1 8 10-12h-9l1-8z",
        "vibrate" => "M8 5h8v14H8zM4 8v8M20 8v8M2 10v4M22 10v4",
        "gift" => "M20 12v9H4v-9M2 7h20v5H2zM12 22V7M12 7H7.5a2.5 2.5 0 010-5C11 2 12 7 12 7zM12 7h4.5a2.5 2.5 0 000-5C13 2 12 7 12 7z",
        "crown" => "M3 18h18M4 18L2 7l5 4 5-7 5 7 5-4-2 11z",
        _ => "M12 22a10 10 0 100-20 10 10 0 000 20z",
    };
    let fill_value = if filled { "currentColor" } else { "none" };
    view! {
        <svg
            viewBox="0 0 24 24"
            width=size
            height=size
            fill=fill_value
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
        >
            <path d=d></path>
        </svg>
    }
    .into_any()
}

pub fn avatar_style(hue: u16, rank: u8, size: u32) -> String {
    let color = if rank > 0 {
        format!(";--c:{}", rank_color(rank))
    } else {
        String::new()
    };
    format!(
        "--h:{hue}{color};width:{size}px;height:{size}px;font-size:{}px",
        (size as f32 * 0.4) as u32
    )
}
