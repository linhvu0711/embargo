# Ask the browser which page is open

To block a site, Embargo asks the browser for the address of each open tab, with Apple events, and swaps a blocked page for its own block page. The person clicks Allow once per browser, sees a page that says how long is left, and keeps their VPN as it is.

## Considered options

- A network filter covers every browser, Firefox too. We turned it down because the person would see a "can't be reached" error in place of our page, and setup needs one more system approval.
- A browser extension blocks before the page loads. We turned it down because the person must install it in every browser they use.

## Consequences

- A browser that can't say which page is open, such as Firefox, is blocked as a whole while a block includes sites. So is one the person hasn't allowed.
- A blocked page can show for a moment before the swap.
- Embargo keeps its own list of browsers. macOS also names apps that aren't browsers as able to open web links, so we can't rely on it.
- Embargo can't see pages inside other apps. The person can put the whole app on a list.
