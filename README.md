<p align="center">
  <img src="docs/media/logo.png" alt="Mangrove" width="260">
</p>

<p align="center">
  <b>The in-game trainer for the game's exe, on any runtime that runs it.</b><br>
  One DLL. No injector. Press <kbd>F4</kbd> in the game and the menu is there.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/runs%20in-the%20game-ff4f8b?style=for-the-badge" alt="runs in the game">
  <img src="https://img.shields.io/badge/written%20in-Rust-8b3cf0?style=for-the-badge" alt="written in Rust">
  <img src="https://img.shields.io/badge/runtime-any%20that%20runs%20the%20exe-22d3ee?style=for-the-badge" alt="any runtime that runs the exe">
  <img src="https://img.shields.io/badge/input-keyboard%20%C2%B7%20XInput%20%C2%B7%20DualSense-ffc15a?style=for-the-badge" alt="keyboard, XInput pad and DualSense">
  <a href="https://discord.gg/ETTaAG4Bn"><img src="https://img.shields.io/badge/Discord-join%20the%20server-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="join the Discord server"></a>
</p>

---

<table>
<tr>
<td width="52%"><img src="docs/media/menu.png" alt="The Mangrove menu"></td>
<td>

### What it is

Mangrove lives inside the game's process. A tiny `winmm.dll` next to the runtime loads it at start,
it finds the game's image, calls the game's own functions on a script thread and draws its menu in a
click-through layer right over the game window: no second program to start, no alt-tab.

### What makes it different

- **Seven tabs, one feel.** Every row is one press away, on the keyboard, an XInput pad or a DualSense, and the legend under the menu shows the keys of whichever you used last.
- **Nothing hidden behind "coming soon" pages.** Features that are still on the way show as one grey `SOON` row where they will live.
- **Safe by design.** God mode holds the game's own health state, and a guard catches a crash the game makes on its own.

</td>
</tr>
</table>

## Features

| Tab | What you get |
|---|---|
| 🧍&nbsp;**Player** | Noclip, god mode, health and armor refill, never wanted, wanted level 0 to 6, bank money, play as any story character, any person or an animal, the wardrobe and other characters' clothes |
| 🚗&nbsp;**Vehicles** | Spawn any vehicle with you in the seat (aircraft start in the air), repair, boost, stop dead, infinite fuel, paint and finish |
| 🎯&nbsp;**Weapons** | Every weapon into the wheel, all explosives, fill or top up all ammo, infinite ammo, items, special guns |
| 👥&nbsp;**Peds** | Pick the ped you look at or anyone nearby: undress, bring, become them; clone yourself, spawn people and animals |
| 🌴&nbsp;**World** | Time of day, freeze time, weather, slow motion |
| 📍&nbsp;**Teleport** | The map destination, hand-picked places, your own saved points (and deleting them), nudge forward or straight up |
| ⚙️&nbsp;**Settings** | Menu colours, position and key |

## Install

1. Download the newest `mangrove-<date>.zip` from **Releases**.
2. Unpack it next to your runtime's exe, so that `winmm.dll` and the `mangrove` folder sit beside it.
3. Start the game and press <kbd>F4</kbd> (the home button on a DualSense, View + Menu on an XInput pad).

That is all: the runtime loads `winmm.dll`, and `winmm.dll` loads Mangrove. Remove the two to go back.
Play in a window or borderless: exclusive fullscreen hides the menu. The menu is its own layer over the game, so to
record it in OBS use display capture rather than window or game capture.

## Controls

| Keyboard | XInput pad | DualSense | Action |
|:---:|:---:|:---:|---|
| <kbd>F4</kbd> | View + Menu | home | open or close the menu |
| <kbd>↑</kbd> <kbd>↓</kbd> | d-pad up, down | d-pad up, down | move |
| <kbd>Enter</kbd> | A | ✕ | pick |
| <kbd>Backspace</kbd> | B | ◯ | back |
| <kbd>Q</kbd> <kbd>E</kbd> or <kbd>←</kbd> <kbd>→</kbd> | LB, RB | L1, R1 | switch tabs |
| | | microphone button | noclip on or off (also in the menu) |
| <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> (or the numpad) | left stick | fly along the camera |
| <kbd>Space</kbd> <kbd>Ctrl</kbd> | R2, L2 | fly up, down |
| <kbd>Shift</kbd> | L3 | five times faster |

While the menu is open the game sees no keys, mouse buttons, mouse movement or pad input at all; while flying
it does not see the flying keys.

## Build from source

```
cargo build --release
```

Add `--features research` for the research tools (native call tracing, memory scans and watches).
`target/release/mangrove_dll.dll` is the trainer, `target/release/winmm.dll` the loader and `mangrove.exe`
the developer CLI that drives a running game through a pipe. `assets/` holds what the menu reads at run time
(fonts, pictures, the places list). `python tools/package.py` lays out and zips the player package into
`release/`. Details: [build and deploy](docs/howto/build-and-deploy.md).

The documentation follows [Diátaxis](https://diataxis.fr): tutorials, how-to guides, reference and
explanation, plus the architecture and the known technical debt. Start at [docs/README.md](docs/README.md).
To contribute, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Community

Questions, bug reports, ideas and clips: join the [Mangrove Discord](https://discord.gg/ETTaAG4Bn). Bugs with steps to reproduce
are also welcome as GitHub issues.

## Credits

**Mangrove** is made by **Nesyth**.

It works with any runtime that runs the game's exe in its own process.
Menu type: [Barlow](https://github.com/jpt/barlow) and [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) under the SIL Open
Font License (`assets/fonts/LICENSE-*.txt`).

## License

Copyright (C) 2026 Nesyth.

Mangrove is free software: you can redistribute it and modify it under the terms of the
[GNU General Public License, version 3](LICENSE), as published by the Free Software Foundation. It comes with
no warranty.

<sub>A fan-made tool for single-player use. Not affiliated with or endorsed by the game's publisher.</sub>
