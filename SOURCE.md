# RefinedVI's source code

RefinedVI is a changed version of [TrueKeys](https://github.com/FiveNine/truekeys) by FiveNine: of its state of 26 December 2026 (commit `20dadda`), changed by jazzuui in December 2026. Both are under the GNU General Public License, version 3 (GPL-3.0-only): see [LICENSE](LICENSE). [THIRD-PARTY.md](THIRD-PARTY.md) names the pictures and the code of others in it.

No game files are in here, and none are needed to build it.

## Building it

You need Windows, [Rust](https://rustup.rs) (it takes the right version from `rust-toolchain.toml`) and Python 3 with Pillow (`pip install pillow`). The tests also need the C++ Build Tools of Visual Studio.

In this folder:

```
python tools/build_icon_library.py
cargo build --release -p truekeys-runtime --features port-mod
```

The first line makes the library with the pictures of the keys (`out\input_icons_truekeys.gfx`), the second one the mod: `target\x86_64-pc-windows-msvc\release\truekeys_runtime.dll`. Rename it to `RefinedVI.dll`.

The tests:

```
cargo test -p truekeys-controls
cargo test -p truekeys-host -p truekeys-runtime --features truekeys-runtime/port-mod
```

## What is different from TrueKeys

TrueKeys puts its code into a patched copy of the game's program. RefinedVI is a mod for a port: one DLL in its `mods` folder. The game's files stay as they are.

| What | Where |
| --- | --- |
| One file for the player, `RefinedVI.ini`, with a line for each action. It is turned into TrueKeys' own format, and a changed file counts at once. | `config/RefinedVI.ini`, `config/refinedvi.tpl`, `crates/controls/src/keys_file.rs` |
| The start as a port's mod. The port's own keyboard mode rests meanwhile. | `crates/runtime/src/port_mod.rs` |
| The mouse in menus and shops: tabs, sliders, lists, racks of clothes, pages over other pages. | `crates/controls/src/menu.rs`, `tabs.rs`, `pages.rs`, `shop.rs` |
| The arrow keys and the letter keys both move through a menu. | `crates/controls/src/nav.rs` |
| A menu that opens is not taken for a minigame. | `crates/controls/src/lockpick.rs` |
| Store and Help can be left out of the pause menu. | `crates/controls/src/menu.rs` |
| The game's control scheme page shows the player's keys, and the keys say what the player's own keyboard says. | `crates/runtime/src/scheme.rs`, `several.rs`, `own_letters.rs`, `crates/host/src/letter.rs` |

Left out, because RefinedVI doesn't use them: TrueKeys' app, its patcher and its documentation.

### New files

- `assets/keycaps/Less.png`
- `config/RefinedVI.ini`
- `config/refinedvi.tpl`
- `crates/controls/src/keys_file.rs`
- `crates/controls/src/lockpick.rs`
- `crates/controls/src/nav.rs`
- `crates/controls/src/pages.rs`
- `crates/controls/src/shop.rs`
- `crates/controls/src/tabs.rs`
- `crates/host/src/letter.rs`
- `crates/runtime/src/own_letters.rs`
- `crates/runtime/src/port_mod.rs`
- `crates/runtime/src/scheme.rs`
- `crates/runtime/src/several.rs`

### Changed files

- `Cargo.lock`
- `Cargo.toml`
- `THIRD-PARTY.md`
- `assets/keycaps/glyphs.bin`
- `crates/controls/Cargo.toml`
- `crates/controls/src/camera.rs`
- `crates/controls/src/config.rs`
- `crates/controls/src/confine.rs`
- `crates/controls/src/door.rs`
- `crates/controls/src/hooks.rs`
- `crates/controls/src/interaction.rs`
- `crates/controls/src/lib.rs`
- `crates/controls/src/menu.rs`
- `crates/controls/src/overlay.rs`
- `crates/controls/src/photo.rs`
- `crates/controls/src/runfiles.rs`
- `crates/controls/src/worldmap.rs`
- `crates/host/src/lib.rs`
- `crates/host/src/lock.rs`
- `crates/host/src/log.rs`
- `crates/host/src/os.rs`
- `crates/host/src/sys.rs`
- `crates/host/src/win.rs`
- `crates/runtime/Cargo.toml`
- `crates/runtime/build.rs`
- `crates/runtime/src/glyphs.rs`
- `crates/runtime/src/icons.rs`
- `crates/runtime/src/lib.rs`
- `tools/build_icon_library.py`
