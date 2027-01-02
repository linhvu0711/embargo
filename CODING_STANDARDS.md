# Coding standards

This file is the Standard: the rules for how code is written in this repo. Read it before you write or review code. Rules a tool checks live in its config (`crates/*/Cargo.toml` lints, `scripts/check.sh`, `scripts/check-core.sh`, `.editorconfig`), not here.
`(name)` after a rule names its source, listed in `docs/standards/sources.md`. `[tool, after #61]` means a tool will check the rule once ticket #61 turns its check on; until then, this line is the rule.
`Old way:` names a way that existing code still uses. Add no new use of it.

## One way for each job

- Starting a thread: `thread::Builder` with a name.
  `Builder` returns an error when the thread can't start; `spawn` panics.
- Blocking a site: ask the browser for its page with Apple events ([ADR 0002](docs/adr/0002-ask-the-browser-for-its-page.md)).
- Calling macOS: objc2's typed bindings. A raw `msg_send!` only calls `super` for a class made with `define_class!`. (objc2-docs)

## Names

- A crate is `embargo-<folder>`, in `crates/<folder>`.
- A getter has no `get_` prefix: `first()`. (rust-api-guidelines)
- A conversion is `as_` when it is cheap and borrows, `to_` when it is costly, `into_` when it takes the value. (rust-api-guidelines)
- A script is `scripts/<kebab-case>.sh`.

## Structure

- `core` decides, `engine` keeps and answers, `mac` acts, `app` draws, `cli` asks, `watcher` brings Embargo back. A rule about blocking goes in `crates/core`, the saved file and the socket in `crates/engine`, a call into macOS in `crates/mac`, a screen in `crates/app`, and the `embargo` command in `crates/cli`. `watcher` only opens Embargo again, and holds no rule and no screen.
- `unsafe` code is only in `mac`. Every other crate sets `unsafe_code = "forbid"`.
- Each `.rs` file starts with a `//!` comment that says what it holds.

## Errors

- A failure the caller can expect returns `Result`. A panic is only for a bug. (rust-book)
- A panic for a bug is `expect("<why it can't fail>")`. A `Mutex` lock is `.lock().unwrap()`.
- Tests, examples and check programs may use `unwrap`. (rust-book)

## Logging

- A log line, a print or an error never holds a page address. Addresses stay in memory.
  One would put a private window's page on the disk.

## Tests

- A unit test sits in a `#[cfg(test)] mod tests` at the end of the file it tests. (rust-book)
- A test's name is a snake_case sentence that says the behavior, and `// Given`, `// When` and `// Then` split its body.
- A check that needs real browsers or apps is a program in `crates/mac/src/bin/` that a script runs, not `cargo test`.
- The block page's script is tested with Node's own test runner, with no packages.
- A check that drives another app waits on that app's signal when it gives a reliable one. When it gives none, the check asks again and again, up to a time limit. This is the one exception to test rule 5.
- A check sleeps for a fixed time only when that time is part of what it measures, as the 30 seconds of the idle measurement.

The test rules. Cite one by number and name, as test rule 5, Real signal.

1. **Worth a test.** A behavior gets a test only when it can break, the break costs something (money, access, saved data, data from outside, or a fixed bug that comes back), and the break could really happen: someone has seen it, or everyday steps lead to it. A double click, a retry, and a crash halfway count as everyday steps. When you cannot name the steps or who saw it, the case gets no new test. Code that runs twice, and two actors that change one target at once, get a test only when the bug could really happen and would cost one of these. No test for what the type checker proves, simple code, fixed text, or wiring.
   Why: each test costs upkeep, so it must guard a break that could really happen and carries a real cost.
2. **Cheapest layer.** Each behavior is tested once, at the cheapest layer that fails when the bug is there. Real parts when they are fast. Logic moves out of slow UI and is tested alone. A browser test only for what needs a browser: layout, focus, pointer input.
   Why: one result tested at two layers doubles the upkeep and slows the suite.
3. **Extend first.** Extend before you add: a new case is a row or a check in an existing test or table. A new test only when no case fits. Setup or a check that two tests share is written once: one helper each test calls, or one table row per case. Each test still makes its own data, per rule 6.
   Why: one place holds each behavior, and the suite grows by lines, not files.
4. **Bug first.** A logic, data, or protocol bug gets a failing test first, then the fix. A purely visual bug (spacing, color, alignment) gets before and after screenshots and no test.
   Why: a test of a visual detail breaks at each restyle and catches nothing.
5. **Real signal.** A test waits on the real signal: an event, a promise, a queue item. It uses a fake clock for time and dates. No sleeps, polling loops, retries, or longer timeouts. A skipped test carries an issue number and a reason.
   Why: a wait on time passes on a fast machine and fails on a busy one.
6. **Own data.** Each test makes its own data and removes it at the end. No test shares a variable or a file with another. Side effects stay in a temp folder or a test database.
   Why: shared data makes tests pass alone and fail together.
7. **Result, not steps.** A test checks the result, not the steps.
   Why: a refactor that keeps the behavior must not break it.
8. **Can fail.** A test must be able to fail: one small code edit turns it red.
   Why: a test that stays green on broken code proves nothing.
9. **Fakes at the edges.** Fakes only at the edges: an outside service, the clock, randomness. The project's own modules stay real, and so does its own database when it has a test database.
   Why: a fake of your own code tests the fake.
10. **Lock tests.** A refactor adds a lock test only for a behavior these rules say gets a test, and only when no test covers it.
   Why: no test is written only to be deleted.
11. **Review asks.** A review asks for a missing test only when the test would catch a real bug in a behavior these rules say gets a test, and no other test catches it, never one check per constant, label, or switch case.
   Why: a review that asks for more brings back the tests these rules leave out.
12. **Fewest tests.** In all work, this rule wins over each rule that asks for more tests. A new test stays only when it guards a break that costs something and could really happen, per rule 1, and no other test catches that break. Prove everything else, each other Done-when line too, with an existing test or a one-time check, and put its result in the PR description. Keep test code as small as it can be while still proving the change. A bug fix usually needs one test; add more when they catch a different way the bug can happen. Extend an existing test or add a table row before writing a new one. Reuse existing setup, and keep each test clean and easy to read: never cram unrelated checks into one test to save lines. Before the PR opens, reread the tests the branch adds, and remove each one that would only fail when another already does.
   Why: each extra test is more to review and keep, and it catches nothing new.
13. **Every order.** The test of a race, when rule 1 gives it one, runs the two actions in every order, or in many random orders, not only the order that broke.
   Why: a race breaks in an order nobody picked, so a test of one order proves little.

## Commits

- A commit subject and a pull request title start with a type, a colon and a space: `feat: add the Lists page`. (conventional-commits)

## Deps

- Rune stays on one fixed commit. Moving to a newer one is a pull request of its own, with every check run ([ADR 0001](docs/adr/0001-rust-and-rune.md)).
- A dependency two crates use is declared once, in `[workspace.dependencies]`. (cargo-book)
- `Cargo.lock` is in git, and a script or workflow passes `--locked` to every cargo command that takes it. (cargo-book)
- `rust-version` in `Cargo.toml` and `channel` in `rust-toolchain.toml` name the same version and move together.
- Each action in a workflow is pinned to a full commit SHA. (github-actions-hardening)

## Config and secrets

- The Developer ID certificate, Apple's notarization login and the update signing key stay in the Keychain of the Mac that makes releases. None goes in the repo or on GitHub.
- The update signing key also has two copies outside that Mac, as #9 says.
- A script or workflow never prints a secret. (github-actions-hardening)
- The bundle ID `io.github.linhvu0711.embargo` and the signing certificate never change ([ADR 0003](docs/adr/0003-outside-the-app-store.md)).

## Stack-specific

Unsafe code and objc2:

- An `unsafe` block holds only the calls that one `// SAFETY:` comment covers. (objc2-docs)
- An Objective-C object is held as `Retained<T>`, and one that may be missing as `Option<Retained<T>>`. (objc2-docs)
- `MainThreadMarker` is made once, on the main thread, and passed down. (objc2-docs)
- A background thread that calls macOS again and again wraps each round in `autoreleasepool`, and only owned values leave it. (objc2-docs)
- Asking the person for Apple events permission happens off the main thread. (objc2-core-services-docs)

Rune:

- [docs/rune.md](docs/rune.md) says how Rune does text fields, Tab, the front window, layout, tests and CPU drawing, with the line in its source. Read it before you search Rune.
- A view is `fn view(s: &S, cx: &mut Cx<S>) -> El`. State changes only in handlers such as `.on_press`. (rune-docs)
- A button that is only an icon has `.role(..)` and `.label(..)`, so VoiceOver can say what it does. (rune-docs)
- A sheet or dialog has `.role("dialog")`, `.label(<title>)` and `.modal(..)`. (rune-docs)
- A color from the prototype is written `Color::srgb(0xRRGGBB)`. (rune-docs)
- A test of a screen opens no window: it uses Rune's `Runtime`. (rune-docs)

The `embargo` command, with clap:

- The command is a `#[derive(Parser)]` struct, and its subcommands are a `#[derive(Subcommand)]` enum in a field that isn't an `Option`. (clap-docs)
- Flag and subcommand names keep clap's default, kebab-case. (clap-docs)
- A usage error exits through clap's own `Error::exit`. (clap-docs)

The MCP, with rmcp:

- Each tool has an `embargo` command that does the same job, and both ship in one pull request. The emergency pass is in neither ([ADR 0004](docs/adr/0004-every-mcp-tool-has-a-command.md)).
- Tools are methods marked `#[tool(description = "..")]` in one `#[tool_router]` impl, and take `Parameters<T>`. (rmcp-docs)
- A refused or failed command, bad input included, returns `Ok(CallToolResult::error(..))` with the message, not `Err(McpError)`. (mcp-spec)
  AI apps hide the message of a protocol error.

Updates, with Sparkle:

- The updater is `SPUStandardUpdaterController`. (sparkle-docs)
- Sparkle's helper programs are signed one at a time with `codesign -o runtime`, never `--deep`. (sparkle-docs)
- `SUPublicEDKey` and `SUFeedURL` are in `Info.plist`. (sparkle-docs)
- A beta release carries `<sparkle:channel>beta</sparkle:channel>`. A release for everyone names no channel. (sparkle-docs)
- `sign_update` or `generate_appcast` signs each update. (sparkle-docs)

Shell scripts:

- A script starts with `#!/usr/bin/env bash`, a comment that says what it does, and `set -euo pipefail`. One that takes arguments has a `usage:` line in that comment. (bash-manual)
- A script that works on repo files first runs `cd "$(dirname "$0")/.."`.
- A script that takes arguments refuses an unknown, missing or extra one: it prints the usage to stderr and exits 64.
- Messages go to stderr, and results to stdout.
- A variable in a `[ ]` test is in quotes. (bash-manual)

## By folder

- `crates/core/`: it is told the time and never reads the clock.
- `crates/app/`: each screen matches [`embargo.html`](docs/prototype/embargo.html) in light and dark, by the rules in [`tokens.md`](docs/prototype/tokens.md) and [`scope.md`](docs/prototype/scope.md). The screens are its library, which builds on any computer. Only `main.rs`, `menu_bar.rs` and `block_screen.rs` use `embargo-mac`.

## Each change

- A stand-in has a comment that names the ticket that removes it, as `until #3`. That ticket also removes the comment and all code that only the stand-in used.

## Not covered

- Logging library: chosen when the first ticket needs logs.
- API shape: Embargo has no public API. The command and the MCP follow their rules above.
