# Embargo

Embargo is a free Mac app that blocks the apps and sites you choose, for the hours you choose. You pick how hard a block is to break: Easy, Hard or Locked.

[Download Embargo](https://linhvu0711.github.io/embargo/) for your Mac. The [issues](https://github.com/linhvu0711/embargo/issues) show what comes next.

[The prototype](docs/prototype/embargo.html) shows every screen. Download it and open it in a browser. [`scope.md`](docs/prototype/scope.md) lists them.

Embargo is for macOS 26 and 27 on Apple silicon.

## Releases

A release goes to people on the beta first, then to everyone. To make one:

1. Set the version in `Cargo.toml`.
2. Save a file as this version writes it. The tests open it with every later version.

   ```bash
   cargo run -p embargo-engine --example saved_file > crates/engine/released/<version>.json
   ```

3. Merge both to `main`, and pull `main` on the Mac that makes releases.
4. Put it on the beta:

   ```bash
   scripts/release.sh <version> --beta
   ```

5. When the beta runs well, offer the same file to everyone:

   ```bash
   scripts/release.sh <version> --everyone
   ```

That Mac needs Xcode's command line tools, `gh` logged in to GitHub, and three things in its Keychain: the Developer ID certificate, Sparkle's update key, and a login for Apple's scan. This command asks for the login and saves it:

```bash
xcrun notarytool store-credentials embargo
```

To get beta versions on your own Mac, run the first line. To stop, run the second.

```bash
defaults write io.github.linhvu0711.embargo Beta -bool true
defaults delete io.github.linhvu0711.embargo Beta
```

## License

[MIT](LICENSE)

The licenses for Sparkle, the Rust packages, Rune, the Rust standard library, and the Wix Madefor Display font are in `Embargo.app/Contents/Resources/THIRD-PARTY-LICENSES.txt`.
