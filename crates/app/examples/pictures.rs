//! Every screen in one fixed state each, for `scripts/pictures.sh`.

use embargo_app::window::{self, Page, Window};
use rune::AppSpec;

/// A name, which `docs/prototype/states.js` has too, and how to get there.
type Scene = (&'static str, fn(&mut Window));

static SCENES: &[Scene] = &[("settings", |window| window.page = Page::Settings)];

fn main() {
    rune::run(AppSpec {
        scenes: SCENES,
        ..window::spec()
    });
}
