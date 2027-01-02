# Embargo

## Commands

- Build: `bash scripts/build-app.sh` makes `target/Embargo.app`. Start it with `open`: run from a terminal, it would use the terminal's permissions.
- Check: `bash scripts/check.sh` runs the checks of a pull request, from the same list as CI. On a Mac it runs every test. On Linux it checks the Mac code with clippy, runs the tests of the parts that build there, and names the tests it left to the Mac. The speed check, `scripts/measure.sh`, runs in CI alone.
- Browsers: `bash scripts/check-browsers.sh` tests every browser on the Mac. It takes over the screen for a few minutes.
- Pictures: `bash scripts/pictures.sh [name]...` puts each screen beside the prototype in `target/pictures/`. Run it after you change a screen, and look at the pairs.
- Speed: `gh workflow run compare-speed.yml --ref <branch>` measures main and the branch in turns on one Mac. Run it after a change to how Embargo starts, to its window, or to how it blocks apps and sites, and put its table in the pull request.

## Rules

- Read [CODING_STANDARDS.md](CODING_STANDARDS.md) before you write or review code.
