# Ship outside the Mac App Store

Embargo is a signed and notarized download on GitHub Releases, and it updates itself with Sparkle. The App Store's sandbox limits how an app can control other apps, and that is how Embargo blocks. Apple's notarization is an automatic scan, so a release doesn't wait for a review.

## Consequences

- We build what the store would give us: the download page, the updates, and the key that signs them.
- The app's ID and the signing certificate must stay the same. macOS ties the person's permissions to them, so a change would make it ask for every permission again.
