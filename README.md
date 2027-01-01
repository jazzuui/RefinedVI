# RefinedVI

Your own keys for everything, and menus and shops that work with the mouse, in GTA VI (Xbox build 1.0.2.1, played on PC through Vodka Continued).

- **Every action has a key of its own.** A port's keyboard mode presses the buttons of a pretend controller, so one key does several things: R reloads, but it also cancels. RefinedVI sends the game its own actions instead: reload is reload, and cancel is cancel.
- **The mouse works in the menus and the shops.** Point at a row and it is marked, click and it is picked. Tabs, sliders and arrows take clicks too.
- **The game shows your keys** in its prompts and hints.
- **Change a key and it counts at once**, also in the middle of the game.
- **A shorter pause menu.** Store and Help are left out of it, and you can bring them back.

It is made for keyboard and mouse. There are no controller settings.

![The page Keybinds: a tab for each group of keys, and the key beside each action](docs/keybinds.jpg)

*Your keys in the pause menu, with my mod [Manage Mods](https://github.com/jazzuui/Game-Menus#manage-mods).*

**Download: [RefinedVI 1.0.1](https://github.com/jazzuui/RefinedVI/releases/tag/v1.0.1)**

**Fluxer server:** [midnightswan.dev/fluxer](https://midnightswan.dev/fluxer), for questions, ideas and news.

> [!WARNING]
> RefinedVI has been tested with one set of mods. It may not work with other mods that change the controls, or with other versions of the port. If something goes wrong, take it out again: see [Removing it](#removing-it).

## What you need

- A legal copy of the game's files: GTA VI for Xbox, build 1.0.2.1.
- Vodka Continued, which plays the game on PC. Tested with 1.1.5. From 1.1.4 on it has two renderers: choose Legacy. RefinedVI does not work with the Native one yet.

It needs neither VISE nor another mod.

**No game files are shared in any of my mods.**

## Installing it

1. Download [RefinedVI 1.0.1](https://github.com/jazzuui/RefinedVI/releases/tag/v1.0.1) and close the game.
2. Copy `RefinedVI.dll` from the zip's `mods` folder into the `mods` folder of Vodka Continued. With the Americas Launcher that is `%LOCALAPPDATA%\vodka-continued\mods` (paste it into File Explorer's address bar).
3. Start the game. RefinedVI makes its folder `mods\RefinedVI` with your key file in it.

While RefinedVI is there, the port's own keyboard mode rests, because both change the same places in the game. Your `bindings.ini` isn't touched.

## Changing a key

**In the game**, with my mod [Manage Mods](https://github.com/jazzuui/Game-Menus#manage-mods) 3.10.0 or newer: the pause menu has the line **Keybinds**. Pick an action there and press its new key. It is saved by itself. The other settings of RefinedVI are on its page under **Mods**, also in the pause menu.

![The pause menu with RefinedVI and Manage Mods: Map, Game, Photo Studio, Settings, Keybinds, Mods and Quit](docs/pause-menu.jpg)

**In the file:** open `mods\RefinedVI\RefinedVI.ini`, change the key behind the action's name and save. It counts as soon as the file is saved.

```ini
; Jumps, climbs and vaults.
jump=Space
jump_2=X
```

- A name with `_2` at its end is a second key for the same action.
- `none` means no key.
- `Mouse1` to `Mouse5`, `WheelUp` and `WheelDown` are keys too.
- `F9` and `F10` belong to Vodka Continued: they open its performance panel and its settings. Choose other keys for the game.
- Keys with a sign on them have the names of an American keyboard: `Semicolon`, `Equals`, `Comma`, `Minus`, `Period`, `Slash`, `Grave`, `LBracket`, `Backslash`, `RBracket`, `Quote`. The key left of Z that many other keyboards have is `Less`. On a German or Swedish keyboard Ö is `Grave` and Ä is `Quote`. The game's hints show what your own keyboard says.
- One key may do several things, each where it applies: Q takes cover on foot and turns left in the air. If two of them apply at the same moment, one press does both.
- `esc_goes_back=1` lets Esc go one step back in the menus. With `0` it closes them, as the game has it.

## The keys

### On foot

| Key | What it does | Name in the file |
| --- | --- | --- |
| W | Walks and runs forward. | `move_forward` |
| S | Walks and runs backward. | `move_backward` |
| A | Walks and runs left. | `move_left` |
| D | Walks and runs right. | `move_right` |
| Shift | Runs faster while it is held. | `sprint` |
| Space or X | Jumps, climbs and vaults. | `jump` |
| Ctrl | Crouches, and stands up again. | `crouch` |
| Ctrl | Dives while swimming. | `dive` |
| Q or Mouse button 5 | Takes cover behind what you stand next to. | `take_cover` |
| E or Right | Uses things and talks to people. | `interact` |
| F | Gets into the nearest vehicle, and lets go of a parachute. | `enter_vehicle` |
| Tab | Picks up a weapon or an item from the ground. | `pick_up` |
| F | Searches people and boxes, and other prompts of that kind. | `loot` |
| C or Middle mouse button | Looks behind you while it is held. | `look_behind` |
| Shift or Enter | A friendly word to the person you look at. | `greet` |
| Space or X | An unfriendly word to the person you look at. | `insult` |
| Backspace | Sits or leans down for a rest where the game allows it. | `rest` |

### Prompts

| Key | What it does | Name in the file |
| --- | --- | --- |
| Shift or Enter | Yes to a prompt, holding on, opening a parachute, coming up from a dive, and skipping a scene. | `prompt_confirm` |
| R or Backspace | No to a prompt, letting go, and leaving a minigame. | `prompt_cancel` |
| Space or X | The other choice of a prompt. | `prompt_option` |

### Fighting

| Key | What it does | Name in the file |
| --- | --- | --- |
| Left mouse button | Shoots and punches. | `fire` |
| Right mouse button | Aims while it is held. | `aim` |
| V | Looks down the sight while you aim. | `aim_down_sight` |
| X | Moves the camera to the other shoulder while you aim. | `switch_shoulder` |
| R | Reloads, and hits with a gun in hand. | `reload` |
| Tab | Opens the weapon wheel while it is held. A short press puts the weapon away. In the wheel the mouse wheel goes through what lies in a slot. | `weapon_wheel` |
| Wheel up | The weapon before this one. | `previous_weapon` |
| Wheel down | The weapon after this one. | `next_weapon` |
| no key | Puts the weapon away with one press. | `holster` |
| G | Throws what you hold. | `throw` |
| G | Sets off a bomb you have placed. | `detonate` |
| Caps Lock or Mouse button 4 | The special ability of the character. | `special_ability` |

### Driving

| Key | What it does | Name in the file |
| --- | --- | --- |
| W | Gas. | `accelerate` |
| S | Brakes, and reverses when you stand still. | `brake` |
| A | Steers left. | `steer_left` |
| D | Steers right. | `steer_right` |
| Space | The handbrake. | `handbrake` |
| F | Gets out of the vehicle. | `leave_vehicle` |
| Mouse button 5 | Sounds the horn. | `horn` |
| H | Switches the headlights. | `headlights` |
| Left mouse button | Shoots from a vehicle. | `fire_from_vehicle` |
| Right mouse button | Aims from a vehicle. | `aim_from_vehicle` |
| X | Ducks in a car, and lets go of a trailer. | `duck_in_vehicle` |
| Shift | Leans forward on a motorbike or bicycle. | `lean_forward` |
| Ctrl | Leans back on a motorbike or bicycle. | `lean_back` |
| Q | Opens and closes the radio menu. | `radio` |
| Comma | The radio station before this one. | `previous_station` |
| Period | The radio station after this one. | `next_station` |
| E | Talks to somebody from the vehicle while it is held. | `talk_from_vehicle` |
| R | Hits from a vehicle, and reloads there. | `hit_from_vehicle` |
| G | The special move of some vehicles. | `special_move` |
| B | The boost of some cars. | `boost` |
| Q | The rear brake of a bicycle. | `rear_brake` |

### Flying

| Key | What it does | Name in the file |
| --- | --- | --- |
| W | More power. | `throttle_up` |
| S | Less power. | `throttle_down` |
| Shift | Nose down. | `pitch_forward` |
| Ctrl | Nose up. | `pitch_back` |
| A | Tilts left. | `roll_left` |
| D | Tilts right. | `roll_right` |
| Q | Turns left. Under a parachute: brakes on the left. | `turn_left_in_air` |
| E | Turns right. Under a parachute: brakes on the right. | `turn_right_in_air` |
| G | The landing gear in and out. | `landing_gear` |
| Up | Straight up and down, for aircraft that can. | `vertical_flight` |
| Num 7 | The target on the left. | `target_left` |
| Num 9 | The target on the right. | `target_right` |

### Phone and map

| Key | What it does | Name in the file |
| --- | --- | --- |
| Up | Takes out the phone. | `phone` |
| V | Opens and closes the map. | `map` |
| Down | The small map. Held: places near you. | `radar` |
| M | Changes the camera view. | `camera_view` |
| Esc or P | Opens and closes the pause menu. With no key at all, Esc does it. | `pause` |
| B | Marks what you look at. | `ping` |
| I | Looks up without the mouse. | `look_up` |
| K | Looks down without the mouse. | `look_down` |
| J | Looks left without the mouse. | `look_left` |
| L | Looks right without the mouse. | `look_right` |

### Menus

| Key | What it does | Name in the file |
| --- | --- | --- |
| Shift or Enter | Picks the marked row. The left mouse button does too. | `menu_confirm` |
| R or Backspace | One step back. The right mouse button does too. | `menu_back` |
| Q | The tab on the left. Only where there are tabs: in menus, and Weapons and Items in the weapon wheel. | `menu_previous_tab` |
| E | The tab on the right. Only where there are tabs, too. | `menu_next_tab` |
| Space or X | The menu's extra command, such as a marker on the map. | `menu_option` |
| F | The menu's other extra command. | `menu_extra` |
| Delete | Deletes the marked thing. | `menu_delete` |
| Ctrl | A few menus: centers the map. | `menu_left_stick` |
| C | A few menus: turns the view. | `menu_right_stick` |

### Other

| Key | What it does | Name in the file |
| --- | --- | --- |
| Alt | Shows how hard the triggers press, for the gym and some minigames. Tap it and move the mouse. | `trigger_pressure` |
| F6 | Frees the mouse for another mod's menu over the game. Press it again to play on. | `free_mouse` |

The arrow keys always move through menus, the phone and the racks in shops, whatever keys you choose.

You can walk and drive with the arrow keys too. Then give `phone`, `radar`, `vertical_flight` and `interact_2` other keys, because they are on the arrow keys by default. A few small things without a name in the file move by themselves: Down also drops your weapon and Left opens the radio, and they are on S and A as soon as you walk with the arrows.

## The mouse

- **In the menus** you point and click: rows, tabs, sliders, arrows, the icons at the edge of the map and the names on the page Jason & Lucia. The right button goes one step back, and the wheel goes through a list.
- **In the shops** it is the same, at a rack of clothes as well as in a list with tabs. A click there only takes what the pointer is on, or what you just picked with the wheel. On anything else it does nothing, so a stray click buys nothing. A double click counts as one. Ammunition comes one kind at a time: the wheel goes to the next one, and a click buys the one you see. Where the game draws a ring around EXIT, hold the right button until it is full.
- **In the Photo Studio** the mouse turns the camera, W, A, S and D move it, the wheel zooms, and Q and E change the page. While you place a light, the mouse turns the light instead. E switches between the light and the camera there.

`mouse_speed`, `aiming_speed` and `driving_speed` in the same file say how fast the mouse turns the camera. `invert_up_and_down=1` turns up and down around, and `camera_behind_vehicle` says when the camera swings back behind the vehicle.

## The pause menu

Store and Help are left out of the pause menu. `store_in_pause_menu=1` and `help_in_pause_menu=1` in the same file bring them back.

## Beside other mods

- A mod with a window of its own, such as an editor, has the keys and the mouse while its window is in front. So has a mod that takes the keys for a window in the game's picture, such as FramedVI. You play on as soon as it is closed.
- Use [FramedVI](https://github.com/jazzuui/FramedVI) 2.1.1 or newer. With 2.1.0, pressing P on an open photo can open its wallpaper window and the pause menu together, and neither can be closed again.
- For a mod that draws its menu into the game's picture, press F6: the mouse is free, and the game gets no keys or clicks. Press F6 again to play on.
- The port's pretend controller rests too. A mod that only listens to a controller hears nothing from your keyboard then; the keys a mod has itself still work.

## Removing it

Close the game and delete `RefinedVI.dll` and the folder `RefinedVI` from `mods`. The port's own keys are back at the next start.

## Building it

RefinedVI is written in Rust. [SOURCE.md](SOURCE.md) says how to build it, and what is different from TrueKeys.

## Changes

**1.0.1**
- The mouse turns the view of other mods at its full speed too, if that view follows the game's own camera. In Vice Living's Rearrange House it was much too slow, above all up and down.
- The mouse works in a window of another mod that takes the keys from the game, such as FramedVI's wallpaper window. RefinedVI held the pointer in the middle of the picture there.
- Tested with Vodka Continued 1.1.5.

**1.0.0**
- The first version.

## Credits

- [TrueKeys](https://github.com/FiveNine/truekeys) by FiveNine: RefinedVI is built on its code. Finding the game's own actions and all the work behind them is theirs.
- meonline42: how a menu's tabs are found, from their work on VODKA.
- [Kenney](https://www.kenney.nl): the pictures of the keys (CC0).

RefinedVI is a changed version of TrueKeys, made in December 2026, and under the same license: the GNU General Public License, version 3 (GPL-3.0-only). See [LICENSE](LICENSE), and [THIRD-PARTY.md](THIRD-PARTY.md) for the pictures and the code of others in it.
