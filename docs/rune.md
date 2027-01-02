# Rune

Facts about Rune that Embargo's screens need, and where each is in Rune's source. [ADR 0001](adr/0001-rust-and-rune.md) says why Embargo uses Rune and pins one commit of it. A line number here is for that commit, `08f34d9`. When `Cargo.toml` pins another commit, check each line again.

## The source

- Cargo keeps the source in `~/.cargo/git/checkouts/rune-*/08f34d9`, after the first build or `cargo fetch`. Each path below starts there. On GitHub it is <https://github.com/anomalyco/rune/tree/08f34d9e8789480cb0285aad6dedb102ddcc7a0d>.
- `docs/api-index.md` lists each method of `El`, `Cx`, `Tx`, `App` and `AppSpec` with its file and line. Search it before the source.
- `docs/kit-api-index.md` lists the public names of Rune's ready-made parts, with no line numbers.
- `crates/rune/README.md` is the guide.
- No index lists the methods of `Runtime` and `TextEdit`. They are in `crates/rune-runtime/src/runtime/api/` and `crates/rune-edit/src/lib.rs`.

## A text field

`field()` in `crates/app/src/parts.rs` makes Embargo's fields.

- **Make.** `text_input(&edit, style)`, `crates/rune-el/src/el/input.rs:101`. It takes more than one line until `.single_line()`, in the same file. `.placeholder(text, color)` is `crates/rune-el/src/el/text/selection/field.rs:74`.
- **Edit.** The state holds a `TextEdit`, `crates/rune-edit/src/lib.rs:97`, and its `text` is what the person typed. `.on_edit(|s| &mut s.edit)` gives Rune that `TextEdit` to write to, `crates/rune-el/src/el/text/selection/field.rs:162`. Use `.on_edit_opt`, `:174`, when the `TextEdit` can be gone: the key press is then dropped. `.on_input_change`, `crates/rune-el/src/el/input.rs:306`, runs after the text changes.
- **Limit.** `.max_len(n)`, `crates/rune-el/src/el/input.rs:191`, counts characters. A paste is cut to fit. Text that the app sets itself is not cut.
- **Submit.** `.on_submit(..)`, `crates/rune-el/src/el/text/selection/field.rs:188`, runs on Return. Without it, Return presses the `default_button` of the window or dialog.
- **Focus.** `.autofocus()`, `crates/rune-el/src/el/focus.rs:682`, focuses the field when its dialog opens. To move the focus later, call `Tx::focus(key, ring)`, `crates/rune-el/src/el/tx/focus.rs:62`, or set `focused` of the `TextEdit`, which wins over `Tx::focus`. `.select_all_on_focus(true)` is `crates/rune-el/src/el/input.rs:272`.

## Tab and buttons

Tab stops at a button only when two things hold:

1. The view calls `cx.web_focus()` each time it runs, `crates/rune-el/src/runtime/cx.rs:502`. Each element with `.on_press` and the role of a button, link, tab, checkbox, switch, radio button or combo box is then a Tab stop. Embargo calls it in `crates/app/src/appearance.rs`.
2. The app calls `.tab_visits_controls(true)`, `crates/rune-host/src/app/options.rs:70`. Without it, the Mac's "Keyboard navigation" setting decides, and with that off Tab visits only text fields and lists. Embargo calls it in `crates/app/src/main.rs`.

`.focusable(..)`, `crates/rune-el/src/el/focus.rs:766`, adds or removes one element. A negative `.tab_index(..)`, `:332`, makes Tab skip it.

A test starts with the Mac's setting on, so a button that lacks step 2 still gets the focus there. Call `Runtime::set_full_keyboard_access(false)`, `crates/rune-runtime/src/runtime/api/settings.rs:393`, to test as on a Mac with the setting off. Then send `Key::Tab`. `Runtime::presented_focus_key()`, `crates/rune-runtime/src/runtime/api/elements.rs:477`, returns the key of the element that shows the focus.

## The front window

An app with no Dock icon, `App::accessory()`, `crates/rune-host/src/app/options/window_policy.rs:177`, doesn't come to the front when it starts.

Rune's own calls don't bring it there. `Tx::focus_window(key)`, `crates/rune-el/src/el/tx/window.rs:70`, and `AppHandle::focus()`, `crates/rune-host/src/app/handle.rs:85`, both end at `activate_for_focus`, `crates/rune-window/src/macos/activation.rs:84`. After the start, that calls `activate()`, and macOS refuses it for such an app. Seen on 2027-01-01 with a small Swift app, which was also refused by `NSRunningApplication.activate`.

Only `activateIgnoringOtherApps(true)` works. Call `come_to_front()` in `crates/mac/src/front.rs`, then open or focus the window.

## Size, wrap and cut

- **Direction.** `el()`, `row()` and `text()` put their children side by side, and `col()` puts them under each other, `crates/rune-el/src/el.rs:468`. Each child stretches across: to full height in a row, to full width in a column. So a box that must fill the width goes in a `col()`, or gets `.grow(1.0)` in a row.
- **Grow.** `.grow(n)`, `crates/rune-el/src/el/layout/spacing.rs:21`, shares the free space and starts from size 0.
- **Shrink.** Nothing shrinks on its own, unlike on a web page. `.shrink()`, `crates/rune-el/src/el/layout/place.rs:156`, lets a box get narrower than its content. To shrink in height too, add `.min_h(0.0)`, `crates/rune-el/src/el/layout/spacing.rs:146`.
- **Scroll.** `.scroll(..)`, `crates/rune-el/src/el/scroll.rs:39`, needs a height limit. Each `col()` between it and the box with that limit gets `.min_h(0.0)`.
- **Wrap.** `.wrap()`, `crates/rune-el/src/el/text/wrap.rs:38`, wraps text. `.flex_wrap()`, `crates/rune-el/src/el/layout/spacing.rs:43`, moves children to a new line.
- **Cut.** `.truncate()`, `crates/rune-el/src/el/text/wrap.rs:112`, cuts to one line with "…". `.max_lines(n)`, `:429`, cuts after `n` lines. `.truncate_middle()`, `:162`, and `.truncate_head()`, `:165`, cut elsewhere. A text field ignores them.
- **Border.** `.border(..)`, `crates/rune-el/src/el/visuals/paint.rs:18`, takes no space, so it lies over the padding. `.border_layout()` makes it take space.

## Tests and pictures

A test opens no window. The tests in `crates/app/src/window.rs` show the whole pattern.

- **Start.** `spec().with_init(..).headless_runtime(size, env)`, `crates/rune-host/src/app/headless.rs:25`, makes a `Runtime`. It doesn't run `on_ready`. Call `frame(0.1)`, `crates/rune-runtime/src/runtime/api/frame.rs:51`, to draw.
- **Find.** `find(key)`, `crates/rune-runtime/src/runtime/api/elements.rs:45`, returns the middle of the element with that `.key(..)`. Two elements with one key: name the parent too, as `parent/child`. `find_by_role("button", "Save")`, `:126`, finds it as VoiceOver does. `presented(key)`, `:241`, returns its box.
- **Click.** `click(key)`, `:98`, waits until the screen is still, clicks, and draws. It panics when the element is missing or out of view.
- **Type.** `key(Key::Text("abc".into()).into())`, `crates/rune-runtime/src/runtime/input/api.rs:339`, types into the focused field, and `key(Key::Enter.into())` presses Return. Both wait for the next `frame`. `Key` is `crates/rune-core/src/keys.rs:305`.
- **Read.** `app.state` is the app's state.

`scripts/pictures.sh` draws on the CPU, with `RUNE_CPU_FIRST=only`, so it needs no graphics card. It leaves out what only the graphics card can draw, `crates/rune-paint/src/needs_gpu.rs`, and prints the name of each once:

- a blur of a whole element, `El::blur`, and `El::drop_shadow`
- a backdrop blur inside another layer
- a mask with a gradient, motion blur, and the blur at the edge of a scroll area
- a custom shader
- a turn that isn't a multiple of 90 degrees: the element is drawn straight
- a part that macOS draws itself, such as a web view or a glass effect: its place stays empty

Ordinary shadows, gradients, pictures, and a backdrop blur outside a layer are drawn. To judge anything in the list, look at the app itself.
