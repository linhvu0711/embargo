# Browsers

What Embargo does when a page on a blocked site is open. [ADR 0002](adr/0002-ask-the-browser-for-its-page.md) says why it asks the browser.

| Browser | What Embargo does | Why |
| --- | --- | --- |
| Safari | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Chrome | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Brave | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Edge | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Opera | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Vivaldi | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Arc | Blocks the whole browser | Homebrew no longer installs it, so the check can't run in it |
| Helium | Swaps the page | Passes every case on macOS 26 and 27, 2026-12-31 |
| Firefox | Blocks the whole browser | Firefox gives no way to ask which site is open |

Embargo doesn't see a browser that isn't in this table.

`bash scripts/check-browsers.sh` tests five cases in each browser on the Mac: a page that was open before Embargo started, the front window, a second window, a background tab, and a private window. To test only some browsers, name them: `bash scripts/check-browsers.sh Safari Chrome`. The check needs the Accessibility permission for Terminal to open a private window in Safari. Without it, that case says `not allowed`.
