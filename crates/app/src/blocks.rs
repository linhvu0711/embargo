//! The Blocks page.

use rune::{El, el};

use crate::card;
use crate::look::Look;
use crate::window::{self, Window};

/// `width` is the page's.
pub fn page(window: &Window, look: &Look, width: f32) -> El {
    let data = &window.data;
    let body = match &data.running[..] {
        [block] => card::large(data, block, look, width),
        _ => el(),
    };
    window::page("Blocks", None, body)
}
