# Embargo prototype: what is in it

Open `embargo.html` in a browser. The panel at the top right switches between states, and the backtick key hides it. The page opens in dark; the app itself starts on System. The app must match this page in every state below, in light and dark.

Other makers' app icons are letter tiles in this copy. The real app shows each app's own icon, read from the Mac it runs on.

Fake time: Wednesday 30 December 2026, 14:36. The clock runs, so waits and breaks count down for real.

## Menu bar
- Menu bar item: icon alone (no block), icon with time left (block running), icon with break time left (on a break). A click opens the menu, a click outside or Esc closes it.
- Menu, no block: next scheduled block, list picker, length (25 min, 1 h, 2 h, 4 h), level (Easy, Hard, Locked), Start button that says when it ends.
- Menu, block running: one card per block, plus "Start another block".
- Open Embargo, Settings, Quit. Quit is off while a Hard or Locked block runs, with the reason.

## Block card (same in the menu, the window, the block page, the block screen)
- Running, Easy: time left, end time, a thick slider with a round handle for the break length (5 to 30 min, 5 min steps with a dot at each, starts at 5, part filled from the start) with a Take button, Stop block.
- Running, Hard: the same buttons, with "after a 30 s wait" under "Take a break".
- Waiting: countdown and Keep going.
- Ready: start the break or stop the block, Keep going, and the 2 minute limit.
- On a break: break time left, when the block comes back, End break, Stop block. On Hard, Stop block waits first and the break goes on while you wait.
- Running, Locked: no breaks. The block page and the block screen show the level and no buttons. Stop block shows only in the menu and the window, and it leads to the emergency pass.
- Emergency pass: shown only after Stop block on a Locked block. Ready: says what it ends and when the next one comes, Keep the block or Use emergency pass. Used: Stop block is off, and the card says "Emergency pass used. Next one on 6 January."
- Several blocks at once: one row each, same height, same columns. In the menu: smaller cards, which scroll on a small screen.

## Window: Blocks
- One block running: a large card in the level's colour with the ring, the time left, the blocked apps and sites around it, and the buttons. Two or more: one row each.
- Nothing running: pick list, length (Other opens the sheet) and level right there, and start.
- Today: a strip of the day with each block on it and a line for now. Blocks that overlap get their own lane.
- Scheduled: rows with name, days, times, list, level, Running or Next tag, on/off switch. A click opens the editor. The switch is off-limits while that block runs on Hard or Locked. Off during Easy stops it. On during its own hours starts it at once. Empty state with Schedule one.
- Start sheet: list, length (choices or own length), level, end time, Start button. No lists: a way to make one. Bad length: message, Start off.
- Schedule sheet: name, list, days, start, end, level. Messages: no name, no day, bad time, same start and end. Runs past midnight: says the end day. Delete with confirm.
- Schedule sheet while that block runs on Hard or Locked: only an earlier start, a later end, more days or a stricter level. A wrong start or end turns red and says which way it can move. Delete off.

## Window: Lists
- Cards with large icons, name, counts, and which scheduled block uses each. Empty state with New list.
- List sheet: name, one field to add an app or a site, items with remove. Suggestions as you type; loading apps (spinner and grey rows, a typed site can go in at once); nothing found; already in the list; a full link keeps only the site; apps that can't be blocked say so.
- Save off with the reason: no name, no items.
- List used by a running Hard or Locked block: add only.
- Delete: refused while a scheduled block uses it, with a way to open that block; else confirm.

## Closing sheets and dialogs
- A click outside or Esc closes them. The first click outside closes an open menu or the search results only.
- Unsaved changes to a list or a scheduled block: asks "Discard your changes?". Cancel does not ask.
- Delete and emergency pass dialogs: a click outside changes nothing. The macOS question needs an answer.
- Block screen: a click outside closes the card. If the block ends while the card is up, it says "The block is over" with Go to <app>. Several blocks: a wider card, one row each.

## Icon buttons
- Icon alone, words on hover and for VoiceOver: New list, Schedule a block, Delete (in a sheet), Copy (turns into a check), Check now, Install and Remove the command line, System / Light / Dark, Remove, Close, Back.
- Words stay where the icon alone is not clear or the action matters: Start a block, Take N min, Stop block, End break, Save, Cancel, Allow, Guide, Open System Settings.

## Window: Settings
- First card right under the page title, with no heading of its own; "Terminal and AI apps" heads the second card.
- Appearance: System (follows the Mac), Light, Dark. It changes the window, the menu, the block page and the block screen.
- Come back if force-quit: switch; off-limits during Hard and Locked; line when macOS stops it.
- Updates: switch, version, Check now; up to date, checking, waits for the block to end, failed.
- Notifications refused: line with a button.
- Browsers: nothing to set up. A line with a button only when macOS doesn't let Embargo see the open site in one.
- Command line: Install, installed, not installed, not removed.
- AI apps: Guide opens numbered steps for Claude Code, Codex and Other. Other also says where to look in Claude Desktop.

## First run
- Step 1: a ready-made first list, untick what you want to keep. The same search as in a list's form adds other apps and sites; they come first, ticked. Its name is a field with "Distractions" filled in; no name keeps Continue off.
- Step 2: allow each browser (with macOS's own question), then Start a block or Schedule one.

## Block page (browser)
- Blocked, waiting, ready, held by two blocks. Taking a break here opens the site at once. Break taken elsewhere: button to the site. Block over: the tab in sight opens the site by itself, and a tab behind it does so once the person sees it.
- The title says the site and when it opens. One block: the level, and no name of the block or its list. Several: one row each, with its name.

## Block screen (apps)
- App hidden: card in the middle, closes with Back to work (the main button) or Esc. Taking a break here opens the app at once.
- App would not hide or quit: card covers the app's window.
- Browser that can't show its open site (Firefox): blocked as a whole, and the card says why.

## Notices
- Block starts in 5 minutes, break ends in 1 minute, updated to 1.2.

## Whole prototype
- Light and dark.

## Not in it
- iPhone and iPad, sync, the web page, and what the `embargo` command prints.
