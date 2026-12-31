# Write the whole app in Rust, with Rune for the screens

The rules, the Mac code, the screens, the `embargo` command and the MCP are all Rust, and [Rune](https://github.com/anomalyco/rune) draws the window, the menu and the block screen. The alternative was Swift with SwiftUI.

With one language, the command and the MCP call the same rules as the screens. Rune can also draw a screen without opening a window, so a check can compare it with the prototype.

## What it costs

- Rune is not at a stable release, and its public API changes without notice. We stay on one fixed commit. Moving to a newer one is a pull request of its own, with every check run.
- Rune draws its own buttons, switches and lists. When Apple changes the look of macOS, ours stay the same until Rune or we change them. SwiftUI would follow by itself.
- An iPhone or iPad app will need some Swift, because Apple makes its Screen Time tools for Swift.
