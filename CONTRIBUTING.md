# Contributing to Mangrove

Thanks for helping. This page says how to build, check and send a change.

## What you need

- Windows 10 or 11 and the stable Rust toolchain (1.88 or newer) with `rustfmt` and `clippy`.
- To try a change in the game: the game's exe, running in a runtime that runs that exe
  as it is. Most changes can only be checked in the game; the unit tests cover the logic that needs no game.

## Build

```
cargo build --release
```

`target/release/mangrove_dll.dll` is the trainer, `target/release/winmm.dll` the loader and
`target/release/mangrove.exe` the CLI. Put them in a run folder as [build and deploy](docs/howto/build-and-deploy.md)
describes.

The research tools (native call tracing, debug-register watches, memory scans and the rest of the
`--research` commands in the [CLI reference](docs/reference/cli.md)) are not part of a normal build. Turn them on
when you need them:

```
cargo build --release --features research
```

## Before you open a pull request

Run the same checks the CI runs:

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --workspace --release
```

## How the code is laid out

Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) first. In short:

- `crates/process` (memory and the game process) ← `crates/hook` (the script hook) ← `crates/game` (the game's
  features) ← `crates/app` (the menu, the overlay, the CLI). A crate never reaches up this chain.
- `crates/ui` (drawing), `crates/catalog` (vehicle, weapon and paint tables) and `crates/pad` (DualSense) are
  leaves.
- In `crates/app`, each menu tab is one file in `src/menu/` with its rows and its actions; the CLI commands
  are tables in `src/cli/`; the research tools live in `src/research/` behind the `research` feature.

Guides: [add a menu row](docs/howto/add-a-menu-row.md), [call a game function](docs/howto/call-a-title-function.md),
[check a change with the CLI](docs/howto/check-with-the-cli.md).

## Rules

- **No comments in the code.** Names and structure carry the meaning; facts about the game go to
  `docs/reference` and `docs/explanation`.
- **Every call into game code goes through the hook**, and pointer arguments are checked first: a bad pointer
  ends the player's session.
- **Do not name the game, its publisher or any runtime** in code, docs or commit messages, and do not commit
  anything taken from the game.
- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org): one subject line
  `type(scope): summary` in the imperative mood, no body. Types: `feat`, `fix`, `perf`, `refactor`, `style`,
  `docs`, `test`, `ci`, `chore`. The scope is optional and names the part touched: `menu`, `ui`, `cli`,
  `research`, `hook`, `game`, `process`, `catalog`, `pad`, `loader`. A breaking change adds `!` after the type.
  Examples: `feat(menu): add a slow motion row`, `fix(hook): wait for the script phase before a spawn`,
  `docs: describe the research build`.
- **Pull requests:** one change each; say how you checked it in the game, and add a picture for any change to
  the menu's look.
- Known debt is listed in [docs/TECH-DEBT.md](docs/TECH-DEBT.md); a change that pays some of it back is welcome.

## License

Mangrove is licensed under the [GNU General Public License, version 3](LICENSE) only. A contribution you submit
is licensed the same way, without any additional terms.
