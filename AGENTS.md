# Embargo

## Commands

- Build: `bash scripts/build-app.sh` makes `target/Embargo.app`. Start it with `open`: run from a terminal, it would use the terminal's permissions.
- Check: `bash scripts/check.sh` runs what a pull request runs.
- Browsers: `bash scripts/check-browsers.sh` tests every browser on the Mac. It takes over the screen for a few minutes.
- Pictures: `bash scripts/pictures.sh [name]...` puts each screen beside the prototype in `target/pictures/`. Run it after you change a screen, and look at the pairs.

## Rules

- Read [CODING_STANDARDS.md](CODING_STANDARDS.md) before you write or review code.
