//! The icons of the prototype, drawn on a square of 24.

use rune::Icon;

/// Lines are 1.9 wide with round ends, unless a shape says otherwise.
macro_rules! icon {
    ($name:literal, $shapes:literal) => {
        Icon::svg(
            $name,
            concat!(
                r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"#,
                $shapes,
                "</svg>"
            ),
        )
    };
}

pub static BLOCKS: Icon = icon!(
    "blocks",
    r#"<circle cx="12" cy="12" r="8.6" stroke-width="3.6" stroke-linecap="butt" stroke-dasharray="5.35 1.405" stroke-dashoffset="2.7"/><circle fill="currentColor" stroke="none" cx="12" cy="12" r="2.4"/>"#
);
pub static LISTS: Icon = icon!(
    "lists",
    r#"<rect fill="currentColor" stroke="none" x="3.5" y="3.5" width="7.6" height="7.6" rx="2.5"/><rect fill="currentColor" stroke="none" x="12.9" y="3.5" width="7.6" height="7.6" rx="2.5"/><rect fill="currentColor" stroke="none" x="3.5" y="12.9" width="7.6" height="7.6" rx="2.5"/><rect fill="currentColor" stroke="none" x="12.9" y="12.9" width="7.6" height="7.6" rx="2.5" opacity=".5"/>"#
);
pub static SETTINGS: Icon = icon!(
    "gear",
    r#"<path d="M4 7.500h8M18.5 7.500H20M4 16.500h1.500M12 16.500h8" stroke-width="2.3"/><circle fill="currentColor" stroke="none" cx="15.3" cy="7.5" r="3.2"/><circle fill="currentColor" stroke="none" cx="8.7" cy="16.5" r="3.2"/>"#
);
pub static HALF: Icon = icon!(
    "half",
    r#"<circle cx="12" cy="12" r="8.3"/><path fill="currentColor" stroke="none" d="M12 3.700a8.3 8.3 0 0 1 0 16.600z"/>"#
);
pub static SHIELD: Icon = icon!(
    "shield",
    r#"<path fill="currentColor" stroke="none" d="M12 2.800l7.8 2.800v5.700c0 4.7-3.2 8.2-7.8 9.9-4.6-1.7-7.8-5.2-7.8-9.900V5.600z"/>"#
);
pub static DISPLAY: Icon = icon!(
    "mon",
    r#"<rect x="3.500" y="4.500" width="17" height="12" rx="3"/><path d="M8.500 20h7M12 16.500V20"/>"#
);
pub static SUN: Icon = icon!(
    "sun",
    r#"<circle fill="currentColor" stroke="none" cx="12" cy="12" r="4.300"/><path d="M12 3v1.500M12 19.500V21M3 12h1.500M19.500 12H21M5.600 5.600l1.100 1.100M17.300 17.300l1.100 1.100M18.400 5.600l-1.100 1.100M6.700 17.300l-1.100 1.100"/>"#
);
pub static MOON: Icon = icon!(
    "moon",
    r#"<path fill="currentColor" stroke="none" d="M20.300 14.300A8.800 8.800 0 0 1 9.700 3.700a8.800 8.800 0 1 0 10.600 10.600z"/>"#
);
pub static PLUS: Icon = icon!("plus", r#"<path d="M12 5v14M5 12h14" stroke-width="2.4"/>"#);
pub static CALENDAR: Icon = icon!(
    "cal",
    r#"<rect x="4" y="5.5" width="16" height="14.5" rx="4"/><path d="M4 10.500h16M8.5 3.500v3.500M15.5 3.500v3.5"/>"#
);
pub static EASY: Icon = icon!(
    "easy",
    r#"<rect fill="currentColor" stroke="none" x="4.5" y="10.5" width="15" height="10.5" rx="3.2"/><path d="M8 11V7.300a4 4 0 0 1 7.5-1.9" stroke-width="2.3"/>"#
);
pub static HARD: Icon = icon!(
    "hard",
    r#"<path d="M7 3.600h10M7 20.400h10" stroke-width="2.3"/><path fill="currentColor" stroke="none" d="M7.7 4.500v2.700c0 2.5 2.8 3.5 3.4 4.8-.6 1.3-3.4 2.3-3.4 4.800v2.700h8.600v-2.700c0-2.5-2.8-3.5-3.4-4.8.6-1.3 3.4-2.3 3.4-4.800V4.500z"/>"#
);
pub static LOCKED: Icon = icon!(
    "locked",
    r#"<rect fill="currentColor" stroke="none" x="4.5" y="10.5" width="15" height="10.5" rx="3.2"/><path d="M8 11V7.500a4 4 0 0 1 8 0V11" stroke-width="2.3"/>"#
);
pub static STOP: Icon = icon!(
    "stop",
    r#"<rect fill="currentColor" stroke="none" x="5.5" y="5.5" width="13" height="13" rx="3.5"/>"#
);
pub static CUP: Icon = icon!(
    "cup",
    r#"<path fill="currentColor" stroke="none" d="M4 8.500h12.500v6a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5z"/><path d="M16.5 10.300h1a2.7 2.7 0 0 1 0 5.400h-1.200M8 3.200v2.300M12.3 3.200v2.3" stroke-width="2"/>"#
);
pub static WINDOW: Icon = icon!(
    "wind",
    r#"<rect x="3.5" y="5" width="17" height="14" rx="3.5"/><path d="M3.5 9.500h17"/>"#
);
pub static POWER: Icon = icon!(
    "power",
    r#"<path d="M12 3.500v8M7.3 6.800a7.3 7.3 0 1 0 9.4 0"/>"#
);
pub static BACK: Icon = icon!("back", r#"<path d="M14.5 6l-6 6 6 6"/>"#);
pub static GO: Icon = icon!(
    "go",
    r#"<path d="M5 12h13.500M13 6l6 6-6 6" stroke-width="2.3"/>"#
);
pub static PLAY: Icon = icon!(
    "play",
    r#"<path fill="currentColor" stroke="none" d="M7.5 5.300v13.400a1.2 1.2 0 0 0 1.8 1l11-6.700a1.2 1.2 0 0 0 0-2l-11-6.700a1.2 1.2 0 0 0-1.8 1z"/>"#
);
pub static DOWN: Icon = icon!("down", r#"<path d="M7 10l5 5 5-5" stroke-width="2.3"/>"#);
pub static CHECK: Icon = icon!(
    "check",
    r#"<path d="M5 12.500l4.5 4.500L19 7.5" stroke-width="2.5"/>"#
);
/// The same with a thicker line, for a small circle.
pub static TICK: Icon = icon!(
    "tick",
    r#"<path d="M5 12.500l4.5 4.500L19 7.5" stroke-width="3.4"/>"#
);
pub static CLOCK: Icon = icon!(
    "clock",
    r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.500V12l3 2"/>"#
);
pub static AGAIN: Icon = icon!("re", r#"<path d="M19 12a7 7 0 1 1-2-4.900M19 4v4h-4"/>"#);
pub static WARN: Icon = icon!(
    "warn",
    r#"<path fill="currentColor" stroke="none" fill-rule="evenodd" d="M10.3 4a2 2 0 0 1 3.4 0l7.8 13.500a2 2 0 0 1-1.7 3H4.200a2 2 0 0 1-1.7-3zM10.9 9l.3 5.200h1.600l.3-5.200zM12 15.600a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.400z"/>"#
);
/// Embargo's own.
pub static MARK: Icon = icon!(
    "mark",
    r#"<circle cx="12" cy="12" r="8.6" stroke-width="3.6" stroke-linecap="butt" stroke-dasharray="5.35 1.405" stroke-dashoffset="2.7"/><path d="M8.6 12h6.8" stroke-width="3"/>"#
);
pub static PEN: Icon = icon!("pen", r#"<path d="M5 19l1-4L16 5l3 3L9 18z"/>"#);
pub static TRASH: Icon = icon!(
    "trash",
    r#"<path d="M4.5 7h15M9.5 7V4.500h5V7M6.5 7l.9 12.500h9.200L17.5 7"/>"#
);
pub static X: Icon = icon!(
    "x",
    r#"<path d="M6.5 6.500l11 11M17.5 6.500l-11 11" stroke-width="2.3"/>"#
);
pub static SEARCH: Icon = icon!(
    "search",
    r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4 4"/>"#
);
pub static UPDATE: Icon = icon!(
    "upd",
    r#"<path d="M12 4v10.500M7.3 10.200L12 15l4.7-4.800M5 19.800h14" stroke-width="2.3"/>"#
);
pub static TERMINAL: Icon = icon!(
    "term",
    r#"<path d="M5.5 7l5 5-5 5M13 17.500h6" stroke-width="2.3"/>"#
);
pub static SPARK: Icon = icon!(
    "spark",
    r#"<path fill="currentColor" stroke="none" d="M11 2.500l2 6a2.8 2.8 0 0 0 1.7 1.700l6 2-6 2a2.8 2.8 0 0 0-1.7 1.700l-2 6-2-6a2.8 2.8 0 0 0-1.7-1.700l-6-2 6-2A2.8 2.8 0 0 0 9 8.500z"/>"#
);
pub static COPY: Icon = icon!(
    "copy",
    r#"<rect x="9" y="9" width="11" height="11" rx="3"/><path d="M15 9V7a3 3 0 0 0-3-3H7a3 3 0 0 0-3 3v5a3 3 0 0 0 3 3h2"/>"#
);
pub static SPIN: Icon = icon!(
    "spin",
    r#"<path d="M12 3.500a8.500 8.500 0 1 1-8.500 8.500" stroke-width="2.600"/>"#
);
