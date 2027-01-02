# A small program brings Embargo back

A block must outlive a force-quit. macOS keeps a program alive only when macOS itself started it, and a person opens Embargo from Finder. So macOS keeps a small program alive, and that program opens Embargo after a force-quit. Before a normal quit, Embargo writes down that it will stay closed.

## Considered options

- macOS could keep Embargo itself alive. We turned it down because an Embargo opened from Finder would have to end and hand over to a second one.

## Consequences

- macOS ties the small program to one build, so Embargo registers it again when the program changed.
- The person can switch the program off in System Settings, under Login Items. Embargo says so in its own Settings and leaves it off.
- Ending Embargo from Terminal counts as a force-quit. A script that must end it asks it to quit.
