# Architecture

## Bird's eye view

Mangrove runs inside the runtime process that runs the title as `mangrove_dll.dll`, loaded by a
`winmm.dll` loader placed next to the runtime's exe ([how](explanation/loading.md)). The same code also runs as a separate process (`--external`), which opens the
runtime process from outside. Either way it finds the title's image
by its PE time stamp, and then works through two channels:

1. **Memory**: plain reads and writes of the title's data (player position, pools, inventory, GPS slots).
2. **The script hook**: a small stub patched into the title's script interpreter. The trainer leaves a
   request in a shared data block, the stub runs it on a script thread inside a native call's window, and
   the trainer reads the results. Everything that must run as the game runs it (spawning, seating, wanted
   level, weather, inventory changes) goes this way.

The menu is a layered, click-through window kept over the game window. Inside the game the runtime's
`GetAsyncKeyState` import is pointed at Mangrove, which keeps the menu keys from the game while the game window
is in front; the external build uses a low-level keyboard hook. The pad is read straight from HID. A named pipe
serves the developer CLI.

```
 keys / pad ──► app (menu, toggles, overlay) ──► game (player, vehicles, inventory, world)
                     │                                 │            │
                     ▼                                 ▼            ▼
                ui (drawing)                     hook (stub)    process (memory)
                                                       │            │
                                                       └────► runtime process: the title's image
```

## Code map

The workspace has leaf crates that know nothing of the game process, the layers that do, and one binary.

| Crate | Path | Role |
|---|---|---|
| `mangrove-process` | `crates/process` | `Game`, the one handle on the game's memory, local or remote: reads, writes, allocation, code patches with the other threads held. Finds the runtime process and the title image; loads the DLL into it; the data folder; the log. |
| `mangrove-hook` | `crates/hook` | Installs the stub (`hook_stub.s`, built to `hook_stub.bin`), finds the player's script thread and handle, runs requests: `call_plain`, `call_native`. |
| `mangrove-game` | `crates/game` | The title's features: player body and position, teleport, god mode, wanted level, weather and time, vehicle pool, model streaming, spawning and seating, inventory and money, the GPS destination, the model registry (character swap), wardrobe requests (outfits, clothes off), nearby peds and their script handles. |
| `mangrove-app` | `crates/app` | The trainer: the menu (`src/menu/`, one file per tab with its rows and actions), background loops (fly, jump, god, world toggles, pad), the overlay window, keyboard hook, the CLI (`src/cli/`, tables of commands) and, with the `research` feature, the research tools (`src/research/`: native call tracing, debug-register watches, memory scans). |
| `mangrove-ui` | `crates/ui` | Draws the overlay with GDI+ into a 32-bit surface the size of the game's client area, in 1080p design units scaled by height / 1080: the menu (72 px from its corner), the info panel (opposite top corner), the notification (bottom centre), preview pictures, private fonts. |
| `mangrove-catalog` | `crates/catalog` | Generated tables: vehicle models, weapons with their parts, ammo items, paints. |
| `mangrove-pad` | `crates/pad` | DualSense reading from HID; named events that tell the runtime to hold the pad from the game. |
| `mangrove` | `apps/mangrove` | The Windows binary: the CLI, which sends a check to the Mangrove in the game through its pipe (or runs the external menu, or `--inject`). |
| `mangrove-loader` | `apps/mangrove-loader` | `winmm.dll`: forwards every export to the system's `winmm.dll` and loads `mangrove\mangrove_dll.dll`. |
| `mangrove-loader-xinput` | `apps/mangrove-loader-xinput` | The same loader built as `xinput1_4.dll`. |
| `mangrove-dll` | `apps/mangrove-dll` | `mangrove_dll.dll`: its `DllMain` starts a thread that calls `mangrove_app::run_in_process`. |

Dependency rules:

- `process` ← `hook` ← `game` ← `app` ← `mangrove`. A crate never reaches up the chain.
- `ui`, `catalog` and `pad` are leaves. Only `app` combines them with the game layers
  (`game` uses `catalog` for weapon parts and vehicle kinds).
- Only `hook` writes code into the title. Only `game` knows title data layouts beyond the image itself.

## Runtime view

`mangrove_app::run_in_process` (the DLL) and `mangrove_app::run --external` start these threads:

| Thread | Work |
|---|---|
| main | creates the overlay window, takes the runtime's key import (or installs the keyboard hook), runs the message loop |
| `key_loop` | inside the game: reads the keys every 8 ms and queues the menu keys and the flying keys |
| `pipe_loop` | inside the game: serves the CLI pipe, one thread per request |
| `worker` | finds the game, drains the key queue into the menu, runs the picked action, draws and presents the panel |
| `hook_loop` | keeps the hook ready: finds the player handle and owner script again every so often |
| `god_loop` | holds the player's health block while god mode or the flight shield is on |
| `fly_loop` | moves the player's body along the camera from the numpad while flying |
| `jump_loop` | turns a jump into a super jump while that toggle is on |
| `world_loop` | never wanted, frozen time, infinite ammo, auto repair |
| `pad_loop` | the DualSense's and the XInput pad's menu buttons, and the DualSense's microphone (fly) button |

A menu pick runs on `worker`. The panel is not redrawn until the action returns: a spawn that streams its
model holds it for a few seconds.

## The path of one action

1. `key_loop` sees F4, then Down and Enter, while the game window is in front, and queues the keys.
2. `worker` moves the cursor; Enter turns the row's `Act` into a call such as `game::spawn`.
3. `game::spawn` streams the model, posts the engine's vehicle cheat through the hook, finds the vehicle in
   the vehicle pool, seats the player, and lifts planes into the air.
4. Each hook request writes the function, mode, arguments and a script of the game's script phase into the
   data block and sets the state to 1. The stub takes it in that script's next native call; the scripts are
   tried in turn for up to 10 s ([hook protocol](reference/hook-protocol.md#a-request)).
5. The result text goes back to the menu's message line.

## Invariants

- **No comments in code.** Names and structure carry the meaning. Facts about the title live in
  `docs/reference` and `docs/explanation`; `docs/reference/addresses.md` is generated from the constants.
- **Addresses are RVAs** against the image found by time stamp `0x6af783d4`. Another exe
  version needs every RVA checked.
- **Every call into title code goes through the hook.** The trainer never creates remote threads in the
  title.
- **Pointer arguments are checked before a call.** A null or stale pointer passed to a title function ends
  the user's game session.
- **The UI thread never waits on the game.** Waiting happens on `worker` and the action threads.
- **One request at a time.** `HookLock` (a named mutex) is held across a request, so a second Mangrove
  process (a CLI check) cannot interleave with the menu.

## Cross-cutting concerns

- **Data folder**: `data_dir()` is the folder of the loaded DLL (or of the binary). The log (`mangrove.log`),
  places, marks, fonts and previews live there.
- **Failure**: a request that no script picks up in 3 s (the pause menu stops scripts) returns `None`, and the
  menu shows the reason. Nothing retries silently.
- **Runtime coupling**: the hook reads the runtime's TLS layout through the title's own probe function, so
  it works on any runtime that maps the exe the same way.
