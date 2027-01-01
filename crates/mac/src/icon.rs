//! The icon of an app, also of one that isn't running.

use std::slice;

use objc2::AnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSWorkspace};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

/// A square picture: four bytes a pixel, from the top left. The color isn't
/// multiplied by the alpha.
pub struct Icon {
    pub side: u32,
    pub rgba: Vec<u8>,
}

/// `side` is in pixels. Nothing when the app isn't on this Mac.
pub fn app_icon(bundle_id: &str, side: u32) -> Option<Icon> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let app =
            workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle_id))?;
        let path = app.path()?;
        let image = workspace.iconForFile(&path);

        let (pixels, row) = (side as isize, side as isize * 4);
        // SAFETY: with no planes given, the bitmap makes and owns its memory.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                pixels,
                pixels,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                row,
                32,
            )
        }?;
        let canvas = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&canvas));
        image.drawInRect(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(f64::from(side), f64::from(side)),
        ));
        canvas.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();

        let data = bitmap.bitmapData();
        if data.is_null() {
            return None;
        }
        // SAFETY: the bitmap is `side` rows of `side * 4` bytes, as asked for
        // above, and lives until the end of this block.
        let drawn = unsafe { slice::from_raw_parts(data, row as usize * side as usize) };
        Some(Icon {
            side,
            rgba: drawn.as_chunks().0.iter().flat_map(unmultiply).collect(),
        })
    })
}

/// macOS draws with colors multiplied by their alpha.
fn unmultiply(pixel: &[u8; 4]) -> [u8; 4] {
    let alpha = u16::from(pixel[3]);
    let color = |value: u8| match alpha {
        0 => 0,
        _ => (u16::from(value) * 255 / alpha).min(255) as u8,
    };
    [color(pixel[0]), color(pixel[1]), color(pixel[2]), pixel[3]]
}
