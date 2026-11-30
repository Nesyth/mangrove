# Technical debt

What is known to need work, most important first. Pick one, fix it, and remove it from this list in the same
pull request.

## Correctness and safety

- **Shared state through statics.** About ninety `static` atomics and mutexes (menu open, toggles, key queues)
  connect the threads. It works, but the flow is hard to follow and hard to test. A few owned state objects
  passed to the threads would make it explicit.
- **`unsafe` without safety notes.** Around 180 `unsafe` blocks wrap Win32 calls and raw memory access. The
  no-comments rule leaves their preconditions undocumented; small safe wrappers in `process` would shrink
  the number.
- **Errors are strings.** Functions return `Result<_, String>` and the menu shows the text. A small error type
  per crate would let callers tell a missing game from a refused request.

## The game binding

- **Addresses are tied to one exe.** Every RVA in `game` and `hook` is for one exe (time stamp
  `0x6af783d4`). Another version needs each one found again; there are no byte-pattern searches.
- **Catalog and places data come from the game.** `crates/catalog` (vehicles, weapons, paints) and
  `assets/interiors.txt` (teleport places) hold names and ids taken from the game. Ideally they would be
  generated on the player's machine from their own copy.
- **The hook stub is a committed binary.** `crates/hook/src/hook_stub.bin` is built from `hook_stub.s` by
  `tools/build_stub.py`; the build does not check that the two match.

## Structure

- **`crates/ui/src/lib.rs` is large** (about 1300 lines): fonts, art, icons, the menu, the info panel, the
  notification and the surface in one file. It would split into `menu`, `panel`, `toast`, `icons` and `text`
  modules.
- **`crates/app/src/toggles.rs`** holds every background loop (fly, jump, god mode, world, pad, fuel, boost).
  Each loop would read better next to the tab that turns it on.
- **The external mode and `--inject`** are kept for runtimes that do not load the `winmm.dll` loader; they
  are rarely tried and may have drifted.

## Testing

- **Only logic that needs no game is tested** (menu navigation, parsers, settings, the CLI table, the catalog,
  the overlay layout, the hook's script ordering). Everything that touches the game is checked by hand in the
  game. Recording a session's memory reads and replaying them would let more of `game` be tested.
- **The pad paths are untested.** The DualSense HID parser and the XInput mapping have no tests and no
  recorded input to run against.

## Tooling

- **The menu header picture** is rendered from `assets/header-source/header.html` with a browser by hand.
- **The release package** (`tools/package.py`) is built by hand; the CI builds but does not publish.
