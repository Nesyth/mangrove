# Add a menu row

Each tab is one file in `crates/app/src/menu/`: `player_tab.rs`, `vehicles_tab.rs` and so on. A tab file
holds the tab's rows, the rows of the lists it opens and the actions of those rows.

1. If the row does something new, add a variant to `Act`, carrying what it needs (`Act::Hour(u32)`).
2. Add the row to the tab's `*_tab_rows` function, as a `(ui::Row, Act)` pair. A row that opens a list uses
   `Act::Open(Sub::...)` with a new `Sub` variant; give the list a `*_rows` function in the same file and add it
   to the dispatch in `Menu::rows` (`menu/mod.rs`).
3. Handle the variant in the tab's `run_*` function. Call the feature in `mangrove-game` and put its text in
   `self.message`. If it needs the game, add it to the `needs_game` list in `Menu::run`.
4. If the row shows details in the side panel, add a case to `Menu::panel` (`menu/panel.rs`).
5. Check the layout without a game:

   ```
   mangrove.exe --preview out.png <tab> <sub>
   ```

A new game feature goes into `crates/game` as a `pub fn` that takes `&Game` and returns the menu's text. The
app calls it as `game::name`.
