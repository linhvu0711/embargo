# Embargo

## Commands

- Build: `bash scripts/build-app.sh` makes `target/Embargo.app`. Start it with `open`: run from a terminal, it would use the terminal's permissions.
- Check: `bash scripts/check.sh` runs what a pull request runs.
- Browsers: `bash scripts/check-browsers.sh` tests every browser on the Mac. It takes over the screen for a few minutes.

## Rules

- `core` decides, `mac` acts, `app` draws. `unsafe` code is only in `mac`.
- Keep page addresses in memory. A log line or an error that holds one puts a private window's page on the disk.
- Move Rune to a newer commit in a pull request of its own ([ADR 0001](docs/adr/0001-rust-and-rune.md)).
