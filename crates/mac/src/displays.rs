//! The displays of the Mac.

use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGError, CGEvent,
    CGGetActiveDisplayList, CGMainDisplayID,
};

use crate::Rect;

/// More than any Mac can drive.
const MOST: u32 = 16;

struct Display {
    place: Rect,
    /// Pixels for each point.
    scale: f64,
}

/// Where an icon in the menu bar is, and the display it is on. `pixels` is its
/// left, its top, its width and its height in the pixels of that display. Two
/// displays can both have such a place, and then the one with the pointer is
/// right, since a person clicks the icon there.
pub fn place_of_icon(pixels: [i32; 4]) -> Option<(Rect, Rect)> {
    let pointer = pointer();
    let mut displays = displays();
    displays.sort_by_key(|display| !display.place.has(pointer));
    displays.iter().find_map(|display| {
        let [x, y, width, height] = pixels.map(|side| f64::from(side) / display.scale);
        let icon = Rect {
            x,
            y,
            width,
            height,
        };
        let middle = (x + width / 2.0, y + height / 2.0);
        display.place.has(middle).then_some((icon, display.place))
    })
}

/// The display that shows the most of a window.
pub fn display_of(window: Rect) -> Rect {
    let places = displays().into_iter().map(|display| display.place);
    places
        .max_by(|one, other| window.shared(*one).total_cmp(&window.shared(*other)))
        .unwrap_or_else(main_display)
}

pub(crate) fn display_with_pointer() -> Rect {
    let pointer = pointer();
    let mut places = displays().into_iter().map(|display| display.place);
    places
        .find(|place| place.has(pointer))
        .unwrap_or_else(main_display)
}

fn main_display() -> Rect {
    CGDisplayBounds(CGMainDisplayID()).into()
}

fn pointer() -> (f64, f64) {
    let now = CGEvent::new(None);
    let place = CGEvent::location(now.as_deref());
    (place.x, place.y)
}

fn displays() -> Vec<Display> {
    let (mut ids, mut count) = ([0; MOST as usize], 0);
    // SAFETY: the array has room for `MOST` displays, and both outlive the call.
    let answer = unsafe { CGGetActiveDisplayList(MOST, ids.as_mut_ptr(), &mut count) };
    if answer != CGError::Success {
        return Vec::new();
    }
    let display = |id: &u32| {
        let mode = CGDisplayCopyDisplayMode(*id);
        let width = CGDisplayMode::width(mode.as_deref()).max(1) as f64;
        let pixels = CGDisplayMode::pixel_width(mode.as_deref()).max(1) as f64;
        Display {
            place: CGDisplayBounds(*id).into(),
            scale: pixels / width,
        }
    };
    ids[..count as usize].iter().map(display).collect()
}
