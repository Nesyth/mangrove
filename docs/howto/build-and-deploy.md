# Build and deploy

1. Test and build:

   ```
   cargo test --workspace
   ```

   The tests need no game. Add `--features research` to build the research tools into the DLL and the CLI.

   ```
   cargo build --release
   ```

2. Copy `target/release/mangrove_dll.dll`, `target/release/mangrove.exe` (the CLI) and the contents of
   `assets/` (`art/`, `fonts/`, `interiors.txt`) into the run folder.
   The DLL cannot be replaced while a game has it loaded: close the game first. The run folder holds:

   | Path | Content |
   |---|---|
   | `interiors.txt` | teleport places (its presence marks the folder as the data folder) |
   | `marks.txt` | the points saved from the menu |
   | `fonts/` | the menu's OFL fonts |
   | `art/` | the header picture (`header-sunset-logo@2x.png`) |
   | `previews/` | `<model id>.jpg` and `weapon_<label>.jpg` pictures for the side panel |
   | `mangrove.log` | the log |
   | `settings.txt` | the menu's colours, key and corner (`menu_theme`, `menu_key`, `menu_corner`); toggles start off every time |

3. Once per runtime build, put `target/release/winmm.dll` next to the runtime's exe and a folder junction
   named `mangrove` beside it that points at the run folder:

   ```
   copy target\release\winmm.dll <runtime folder>\
   mklink /J <runtime folder>\mangrove <run folder>
   ```

4. Start the game. The runtime loads `winmm.dll`, which loads Mangrove ([how](../explanation/loading.md)).
   `mangrove.exe --inject` (remote thread) and `mangrove.exe --external` (the menu outside the game) remain
   for runtimes that do not load the loader.

## The menu header picture

`assets/art/header-sunset-logo@2x.png` (1040 x 336, drawn at 520 x 168) is rendered from
`assets/header-source/header.html` and its photo. Put Yellowtail (Google Fonts) next to the page,
then render it with a headless browser at scale 2:

```
msedge --headless=new --force-device-scale-factor=2 --window-size=520,168 --screenshot=header-sunset-logo@2x.png header.html
```

The version chip is drawn by the menu itself from the crate version.

## A package for players

```
python tools/package.py
```

It builds the loader, its `xinput1_4.dll` twin and the DLL with build paths remapped, lays out
`release/mangrove-<date>/` (`winmm.dll`, `mangrove/` with the DLL, `interiors.txt` and the fonts,
`alternative/xinput1_4.dll`, `README.txt`), refuses any file that carries a personal path or name, and zips it.

To rebuild the hook stub after editing `crates/hook/src/hook_stub.s`, run `python tools/build_stub.py`, then
put the printed trampoline offset in `TRAMP` (`crates/hook/src/lib.rs`) and raise `VERSION`.
`python tools/build_stub.py --check` confirms that the checked-in binary matches the source.

To refresh [the address table](../reference/addresses.md), run `python tools/gen_addresses.py`.
