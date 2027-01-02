//! The ring around a timer: a wall of 48 blocks, denser with each level, and
//! open at the top on a break.

use rune::{Color, El, Shape, el};

use crate::look::Tone;
use crate::model::Span;
use crate::time::Moment;

pub const BLOCKS: u8 = 48;
/// The prototype draws the ring on a square of this width.
const DRAWING: f32 = 300.0;
/// From the middle of the ring to the middle of a block.
const RADIUS: f32 = 128.0;
/// This many blocks go on each side of the top.
const DOOR: u8 = 4;

/// How many blocks still stand.
pub fn lit(span: Span, now: Moment) -> u8 {
    let part = (span.until - now) as f32 / (span.until - span.from) as f32;
    (part * f32::from(BLOCKS))
        .ceil()
        .clamp(0.0, f32::from(BLOCKS)) as u8
}

/// The blocks go out clockwise from the top.
pub fn ring(tone: &Tone, side: f32, lit: u8, open: bool, on: Color, off: Color) -> El {
    let scale = side / DRAWING;
    let (width, height) = tone.wall;
    let radius = (width / 2.0).min(3.5) * scale;
    let (x, y) = (width / 2.0 * scale, height / 2.0 * scale);
    let wall = (0..BLOCKS)
        .filter(|block| !open || (DOOR..BLOCKS - DOOR).contains(block))
        .fold(Shape::new(), |wall, block| {
            let turn = (f32::from(block) + 0.5) * 360.0 / f32::from(BLOCKS);
            let (sin, cos) = turn.to_radians().sin_cos();
            let at = |x: f32, y: f32| {
                let y = y - RADIUS * scale;
                let (x, y) = (x * cos - y * sin, x * sin + y * cos);
                format!("{:.3} {:.3}", side / 2.0 + x, side / 2.0 + y)
            };
            let corner = format!("A{radius} {radius} 0 0 1");
            let path = format!(
                "M{}L{}{corner} {}L{}{corner} {}L{}{corner} {}L{}{corner} {}Z",
                at(radius - x, -y),
                at(x - radius, -y),
                at(x, radius - y),
                at(x, y - radius),
                at(x - radius, y),
                at(radius - x, y),
                at(-x, y - radius),
                at(-x, radius - y),
                at(radius - x, -y),
            );
            wall.fill_svg(&path, if block >= BLOCKS - lit { on } else { off })
        });
    el().size(side, side).shape(wall)
}
