//! The colors, text sizes and shadows of the prototype.

use rune::tok::TextStyle;
use rune::{Color, El, Shadow};

/// Chromium fits the font of the prototype to a chosen height of its small
/// letters, so every text is this much larger than its size in the CSS.
const TEXT_SCALE: f32 = 1.0772;
/// Chromium draws text of 13 pixels at these two weights larger still.
const TEXT_SCALE_13: f32 = 1.16;
/// Timers are fitted to the height of their digits.
const DIGITS_SCALE: f32 = 1.0909;
/// Rune blends the colors of a gradient in sRGB and a browser in Oklab. This
/// many steps in between look the same.
const RAMP_STEPS: u8 = 15;

/// The colors that change between light and dark.
pub struct Look {
    pub dark: bool,
    pub page: Color,
    pub card: Color,
    pub text: Color,
    /// Small words, and words that matter less.
    pub text2: Color,
    pub line: Color,
    pub edge: Color,
    pub fill: Color,
    pub fill_hover: Color,
    /// A switch that is off.
    pub off: Color,
    pub hover: Color,
    /// The chosen part of a segmented control.
    pub segment: Color,
    /// The main button, and the words on it.
    pub ink: Color,
    pub ink_hover: Color,
    pub ink_text: Color,
    pub focus: Color,
    /// A switch that is on.
    pub on: Color,
    /// The word for what macOS allows.
    pub allowed: Color,
    /// A ticked circle.
    pub brand: Color,
    pub red: Color,
    pub red_soft: Color,
    pub warm_soft: Color,
    pub warm_text: Color,
    /// The back of a menu, over a blur.
    pub glass: Color,
    pub side: Color,
    /// The open page in the side bar.
    pub nav: Color,
    /// Dims the window behind a sheet.
    pub scrim: Color,
}

impl Look {
    pub fn new(dark: bool) -> Self {
        let white = Color::srgb(0xffffff);
        if dark {
            return Self {
                dark,
                page: Color::srgb(0x0d0e11),
                card: Color::srgb(0x181a1e),
                text: Color::srgb(0xf2f3f5),
                text2: Color::srgb(0xa3a8af),
                line: white.alpha(0.085),
                edge: white.alpha(0.07),
                fill: white.alpha(0.095),
                fill_hover: white.alpha(0.15),
                off: white.alpha(0.2),
                hover: white.alpha(0.05),
                segment: Color::srgb(0x4a4d53),
                ink: white,
                ink_hover: Color::srgb(0xdcdee1),
                ink_text: Color::srgb(0x13161c),
                focus: Color::srgb(0x5ba0fa),
                on: Color::srgb(0x29ac68),
                allowed: Color::srgb(0x79dd9f),
                brand: Color::srgb(0xe54723),
                red: Color::srgb(0xff7676),
                red_soft: Color::srgb(0xf96b6b).alpha(0.17),
                warm_soft: Color::srgb(0xec9532).alpha(0.16),
                warm_text: Color::srgb(0xfbb961),
                glass: Color::srgb(0x181c21).alpha(0.86),
                side: Color::srgb(0x13161b).alpha(0.9),
                nav: white.alpha(0.1),
                scrim: Color::srgb(0x000000).alpha(0.55),
            };
        }
        let text = Color::srgb(0x13161c);
        Self {
            dark,
            page: Color::srgb(0xf2f3f6),
            card: white,
            text,
            text2: Color::srgb(0x585c64),
            line: text.alpha(0.09),
            edge: text.alpha(0.07),
            fill: text.alpha(0.065),
            fill_hover: text.alpha(0.11),
            off: text.alpha(0.17),
            hover: text.alpha(0.045),
            segment: white,
            ink: Color::srgb(0x171b21),
            ink_hover: Color::srgb(0x2c3139),
            ink_text: white,
            focus: Color::srgb(0x2f7fe3),
            on: Color::srgb(0x0fa05c),
            allowed: Color::srgb(0x006f38),
            brand: Color::srgb(0xe54723),
            red: Color::srgb(0xc51b32),
            red_soft: Color::srgb(0xdb2e40).alpha(0.11),
            warm_soft: Color::srgb(0xed9435).alpha(0.17),
            warm_text: Color::srgb(0x9b4805),
            glass: Color::srgb(0xf5f7f9).alpha(0.84),
            side: Color::srgb(0xe3e6eb).alpha(0.8),
            nav: white,
            scrim: Color::srgb(0x121720).alpha(0.34),
        }
    }

    /// The shadow of a card that lies on the page.
    pub fn raise(&self, el: El) -> El {
        let el = el.box_shadow(edge(0.5, self.edge));
        if self.dark {
            el.box_shadow(cast(1.0, 2.0, Color::srgb(0x000000).alpha(0.3)))
        } else {
            el.box_shadow(cast(1.0, 2.0, shade(0.06)))
                .box_shadow(cast(6.0, 18.0, shade(0.045)))
        }
    }

    /// The shadow of a sheet or a menu above the page.
    pub fn float(&self, el: El) -> El {
        if self.dark {
            el.box_shadow(edge(0.5, Color::srgb(0xffffff).alpha(0.17)))
                .box_shadow(cast(18.0, 54.0, Color::srgb(0x000000).alpha(0.6)))
        } else {
            el.box_shadow(edge(0.5, Color::srgb(0x000000).alpha(0.16)))
                .box_shadow(cast(18.0, 50.0, Color::srgb(0x0e1624).alpha(0.3)))
        }
    }
}

/// The dark blue of shadows.
pub fn shade(alpha: f32) -> Color {
    Color::srgb(0x11161f).alpha(alpha)
}

/// A shadow straight down.
pub fn cast(y: f32, blur: f32, color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y,
        blur,
        spread: 0.0,
        color,
        inset: false,
    }
}

/// A line around the outside.
pub fn edge(width: f32, color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread: width,
        color,
        inset: false,
    }
}

/// A thin line of light along the inside of the top.
pub fn shine(color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.5,
        blur: 0.0,
        spread: 0.0,
        color,
        inset: true,
    }
}

/// Text by its size, weight and line height in the prototype's CSS.
pub fn font(size: f32, weight: f32, line: f32) -> TextStyle {
    let larger = size == 13.0 && (weight == 500.0 || weight == 600.0);
    let scale = if larger { TEXT_SCALE_13 } else { TEXT_SCALE };
    TextStyle::new(size * scale, weight).lh(line)
}

/// The name of a page, a card or a dialog, with its letters closer together.
pub fn title(size: f32, weight: f32, line: f32) -> TextStyle {
    font(size, weight, line).tracking(-0.024 * size)
}

/// A timer.
pub fn digits(size: f32) -> TextStyle {
    TextStyle::new(size * DIGITS_SCALE, 700.0)
        .lh(size)
        .tracking(-0.03 * size)
        .features("tnum")
}

/// The two ends of a gradient.
#[derive(Clone, Copy)]
pub struct Ramp(pub Color, pub Color);

impl Ramp {
    pub fn blue() -> Self {
        Self(Color::srgb(0x2692e1), Color::srgb(0x285cc2))
    }
    pub fn violet() -> Self {
        Self(Color::srgb(0x9d69d2), Color::srgb(0x613db5))
    }
    pub fn ink() -> Self {
        Self(Color::srgb(0x494d55), Color::srgb(0x1c1f25))
    }
    pub fn green() -> Self {
        Self(Color::srgb(0x36ac62), Color::srgb(0x00794c))
    }
    pub fn amber() -> Self {
        Self(Color::srgb(0xe99b2a), Color::srgb(0xc85d00))
    }
    pub fn red() -> Self {
        Self(Color::srgb(0xe64340), Color::srgb(0xac002f))
    }
    /// Embargo's own orange.
    pub fn brand() -> Self {
        Self(Color::srgb(0xdd4115), Color::srgb(0x8d0727))
    }

    /// The color stops, with the last color reached at `end`.
    pub fn stops(self, end: f32) -> Vec<(f32, Color)> {
        let (from, to) = (self.0.to_oklab(), self.1.to_oklab());
        (0..RAMP_STEPS)
            .map(|step| {
                let part = f32::from(step) / f32::from(RAMP_STEPS - 1);
                let mixed = std::array::from_fn(|n| from[n] + (to[n] - from[n]) * part);
                (part * end, Color::from_oklab(mixed))
            })
            .collect()
    }
}

/// The colors of one level, or of a break.
#[derive(Clone, Copy)]
pub struct Tone {
    pub ramp: Ramp,
    /// Flat marks: the dot in the side bar and the ring on a white card.
    pub mark: Color,
    /// The light in the middle of a block card.
    pub glow: Color,
    /// The light in the corner of a chosen level.
    pub light: Color,
    /// The lower end of a button.
    pub button: Color,
    /// The lower end of a block in the day strip.
    pub strip: Color,
    /// Words on a white button, and that button under the pointer.
    pub deep: Color,
    pub pale: Color,
    /// A small icon on a light and on a dark page.
    pub tint: [Color; 2],
    /// Width and height of one block of the ring, of a ring of 300.
    pub wall: (f32, f32),
}

impl Tone {
    /// Embargo's own color, with the ring of Hard.
    pub fn brand() -> Self {
        Self {
            ramp: Ramp::brand(),
            glow: Color::srgb(0xea4d25),
            ..Self::hard()
        }
    }

    pub fn easy() -> Self {
        Self {
            ramp: Ramp(Color::srgb(0x007f60), Color::srgb(0x004647)),
            mark: Color::srgb(0x06976d),
            glow: Color::srgb(0x198a6a),
            light: Color::srgb(0x218e6e),
            button: Color::srgb(0x006a4c),
            strip: Color::srgb(0x006244),
            deep: Color::srgb(0x072e20),
            pale: Color::srgb(0xe9f1ed),
            tint: [Color::srgb(0x006d4b), Color::srgb(0x79dbb2)],
            wall: (4.5, 18.0),
        }
    }

    pub fn hard() -> Self {
        Self {
            ramp: Ramp(Color::srgb(0xc84b0c), Color::srgb(0x811e1b)),
            mark: Color::srgb(0xe76612),
            glow: Color::srgb(0xd4561e),
            light: Color::srgb(0xd95b25),
            button: Color::srgb(0xb03300),
            strip: Color::srgb(0xa62800),
            deep: Color::srgb(0x3a1e10),
            pale: Color::srgb(0xf5ede9),
            tint: [Color::srgb(0x973900), Color::srgb(0xffa673)],
            wall: (10.5, 23.0),
        }
    }

    pub fn locked() -> Self {
        Self {
            ramp: Ramp(Color::srgb(0x880a19), Color::srgb(0x320007)),
            mark: Color::srgb(0xc52a33),
            glow: Color::srgb(0x941c23),
            light: Color::srgb(0x992127),
            button: Color::srgb(0x710003),
            strip: Color::srgb(0x670000),
            deep: Color::srgb(0x3b1c1a),
            pale: Color::srgb(0xf5eceb),
            tint: [Color::srgb(0xa1252a), Color::srgb(0xff9791)],
            wall: (14.6, 29.0),
        }
    }

    pub fn on_break() -> Self {
        Self {
            ramp: Ramp(Color::srgb(0x0078b9), Color::srgb(0x233783)),
            mark: Color::srgb(0x1e86cd),
            glow: Color::srgb(0x0f83c4),
            light: Color::srgb(0x1988c9),
            button: Color::srgb(0x0063a2),
            strip: Color::srgb(0x005a98),
            deep: Color::srgb(0x10283e),
            pale: Color::srgb(0xe9eff5),
            tint: [Color::srgb(0x005da4), Color::srgb(0x75cbff)],
            wall: (10.5, 18.0),
        }
    }
}
