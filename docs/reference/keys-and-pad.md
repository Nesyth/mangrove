# Keys and pad

Keys act only while the game window is in front. Inside the game Mangrove reads them with `GetAsyncKeyState` and
answers "up" to the runtime for the keys it holds ([how](../explanation/loading.md#keys)); the external build
uses a low-level keyboard hook instead.

## Menu

| Key | Pad | Action |
|---|---|---|
| F4 | home | open or close the menu |
| Up, Down | d-pad up, down (held: repeat after 400 ms) | move |
| Enter | cross | pick |
| Backspace | circle | back |
| Left, Q | d-pad left, L1 | previous tab |
| Right, E | d-pad right, R1 | next tab |

While the menu is open the game does not see these keys. The pad is held from the game through the named
event `Local\VTrainerMenu`, for a runtime that reads the DualSense itself.

## Flying

| Key | Pad | Action |
|---|---|---|
| | microphone button | noclip on or off (also PLAYER › NOCLIP in the menu) |
| W / S, Numpad 8 / 5 | left stick up / down | forward / back along the camera |
| A / D, Numpad 4 / 6 | left stick left / right | left / right |
| Space / Ctrl, Numpad 9, 7 / 3, 1 | R2 / L2 | up / down |
| Shift or Numpad 0 (held) | L3 (held) | five times faster |
| Numpad + / - | | speed up / down |

While flying these keys, the left stick, the triggers and L3 are kept from the game (keys through
`GetAsyncKeyState`, the pad through the game's `XInputGetState` import; a runtime can also read `Local\VTrainerFly`).
While the menu is open the game gets no keys, mouse buttons, mouse movement (`GetCursorPos` is held) or pad input. Turning flying off drops the player from where
they are.

## Tabs

`PLAYER`, `VEHICLES`, `WEAPONS`, `PEDS`, `WORLD`, `TELEPORT`, `SETTINGS`.
Each tab is split into sections; features still to come show as grey `SOON` rows where they will live.

## The game's pad

In the game, Mangrove also takes the runtime's `XInputGetState` import (pad 0). It passes the real pad through and,
while `--pad` holds a virtual one, adds its buttons, triggers and sticks (a missing pad then reads as connected).
While a virtual pad or key is held, the runtime's `GetForegroundWindow` answers with the game window, so the game
reads it without focus.

## XInput pad

When the game reads a pad through XInput, View + Menu together open or close the menu; while it is open the d-pad
moves, A picks, B goes back, LB / RB change tabs, and holding up or down repeats. The legend under the menu shows the
keys of the last input that was used: the keyboard, the XInput pad or the DualSense.
