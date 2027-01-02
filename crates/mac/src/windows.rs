//! The windows that are on screen, as macOS lists them. No permission needed.

use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
};

use crate::Rect;

pub struct Windows(Vec<(i32, Rect)>);

impl Windows {
    /// Those on layer 0, where an app's own windows are.
    pub fn on_screen() -> Windows {
        Self::listed(|layer| layer == 0)
    }

    /// Those that stand above them, as a panel, a menu and the Dock do.
    pub fn above() -> Windows {
        Self::listed(|layer| layer > 0)
    }

    fn listed(on_layer: fn(i32) -> bool) -> Windows {
        let list = CGWindowListCopyWindowInfo(
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements,
            kCGNullWindowID,
        );
        let Some(list) = list else {
            return Windows(Vec::new());
        };
        // SAFETY: macOS documents this array as dictionaries keyed by string.
        let list: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
            unsafe { CFRetained::cast_unchecked(list) };
        let windows = list.iter();
        Windows(windows.filter_map(|one| read(&one, on_layer)).collect())
    }

    /// The windows of one process.
    pub fn of(&self, pid: i32) -> impl Iterator<Item = Rect> {
        self.0
            .iter()
            .filter(move |(owner, _)| *owner == pid)
            .map(|(_, rect)| *rect)
    }
}

/// The owner and place of a window, if it is on such a layer.
fn read(window: &CFDictionary<CFString, CFType>, on_layer: fn(i32) -> bool) -> Option<(i32, Rect)> {
    // SAFETY: these are constant strings of the framework.
    let (layer, owner, bounds) = unsafe { (kCGWindowLayer, kCGWindowOwnerPID, kCGWindowBounds) };
    let number = |key| window.get(key)?.downcast_ref::<CFNumber>()?.as_i32();
    if !on_layer(number(layer)?) {
        return None;
    }
    let bounds = window.get(bounds)?;
    let mut rect = CGRect::default();
    // SAFETY: the value is a dictionary and `rect` outlives the call.
    let read = unsafe { CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref(), &mut rect) };
    read.then_some((number(owner)?, rect.into()))
}

impl From<CGRect> for Rect {
    fn from(rect: CGRect) -> Self {
        Rect {
            x: rect.origin.x,
            y: rect.origin.y,
            width: rect.size.width,
            height: rect.size.height,
        }
    }
}
