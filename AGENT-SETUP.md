# Setting up keys and camera: for an AI agent

A person gave you this file so that you set up the RCL client (0.2.9-r, Windows) for them. Everything is in one text
file, `user.cfg`, in the same folder as `rcl.exe`. You need no other file and no internet.

## Rules
- The game writes `user.cfg` itself. Ask the person to close the game before you change the file.
- No `user.cfg` yet: ask the person to start the game once and close it. That first start already copies the settings of
  Armagetron Experimental, if it is installed.
- Copy `user.cfg` to `user.cfg.bak` first. Change only the lines you need.
- Lines that start with `PASSWORD` are stored logins: do not show, copy or send them, and do not send the file anywhere.
- Read other games' settings files, never change them.
- Show the person the keys and camera you are about to set, and wait for their yes.

## Ask first
1. Do you have settings in another Armagetron or Retrocycles to copy, or do you want to say what you like?
   Look for `user.cfg` or `user_*.cfg` below `%APPDATA%` in folders whose name has Armagetron or Retrocycles in it.
2. Which keys turn left and right, which one brakes, and is the brake held down or switched on and off?
3. Camera: high and far back, close behind, or from the bike?

## Format
One setting a line: `NAME value`. A space inside a text is written `\ `, a backslash `\\`. `#` starts a comment line; the
game drops comments when it saves.

## Keys
```
KEYBOARD SCANCODE_LEFT PLAYER_BIND CYCLE_TURN_LEFT 1
```
- One key does one thing; one thing may have many keys. If a key is there twice, the first line counts.
- Keep at least one key each for `CYCLE_TURN_LEFT` and `CYCLE_TURN_RIGHT`. Without both, the game ignores all key lines and
  uses its built-in keys.
- Once the file has key lines, they are the whole set: keep the lines for chat, scores and the menu.

**Built-in keys**, for a person with no settings of their own: Left or U and Right or O turn, Down or I brakes while held, V or C
switches the view, J, L and K glance left, right and back, Return chats, Tab shows the scores, Escape opens the menu, N toggles
full screen, P pauses, Home or B toggles spectating. F1 to F12, T, Backspace and the number row send instant chats. Space does nothing.

**Key names** after `SCANCODE_` are places on a US keyboard: `A` to `Z`, `0` to `9`, `F1` to `F13`, `UP DOWN LEFT RIGHT SPACE
RETURN TAB ESCAPE BACKSPACE LSHIFT RSHIFT LCTRL RCTRL LALT RALT CAPSLOCK INSERT DELETE HOME END PAGEUP PAGEDOWN PAUSE
PRINTSCREEN SCROLLLOCK NUMLOCK BACKSLASH NONUSBACKSLASH APPLICATION`, the characters `` - = [ ] ; ' ` , . / ``, `KEYPAD_0` to `KEYPAD_9`,
`KEYPAD_ENTER KEYPAD_PLUS KEYPAD_MINUS KEYPAD_MULTIPLY KEYPAD_DIVIDE KEYPAD_PERIOD`, and the mouse `MOUSE_1` to `MOUSE_5`.

**What a key can do**
- Riding: `CYCLE_TURN_LEFT CYCLE_TURN_RIGHT CYCLE_BRAKE` (while held) `CYCLE_BRAKE_TOGGLE` (on, off) `CHAT TOGGLE_SPECTATOR`,
  `INSTANT_CHAT_1` to `INSTANT_CHAT_26` (their texts are `INSTANT_CHAT_STRING_1_1` and so on)
- View: `SWITCH_VIEW GLANCE_LEFT GLANCE_RIGHT GLANCE_BACK GLANCE_FORWARD LOOK_LEFT LOOK_RIGHT BANK_UP BANK_DOWN ZOOM_IN ZOOM_OUT
  MOVE_LEFT MOVE_RIGHT MOVE_UP MOVE_DOWN MOVE_FORWARD MOVE_BACK`
- Game: `INGAME_MENU SCORE CONSOLE_INPUT MESS_UP MESS_DOWN MESS_END SCREENSHOT PAUSE_GAME TOGGLE_FULLSCREEN TOGGLE_MOUSEGRAB
  RELOAD_TEXTURES`

**From an older settings file.** It has numbers in place of names, `KEYBOARD 276 PLAYER_BIND ...`. They are SDL 1.2 key codes:
32 to 126 are the ASCII characters (97 to 122 are `a` to `z`), 8 backspace, 9 tab, 13 return, 19 pause, 27 escape,
127 delete, 256 to 265 keypad 0 to 9, 266 keypad period, 267 divide, 268 multiply, 269 minus, 270 plus, 271 keypad enter,
273 up, 274 down, 275 right, 276 left, 277 insert, 278 home, 279 end, 280 page up, 281 page down, 282 to 293 F1 to F12,
294 F13, 303 right shift, 304 left shift, 305 right ctrl, 306 left ctrl, 307 right alt, 308 left alt, 316 print screen, 319 application (menu key),
330 to 334 mouse 1 to 5 (4 and 5 are the wheel), 324 to 329 are mouse and wheel movement: leave them out. In Retrocycles the numbers may mean something else: ask the person to check each key.
Those codes are characters, not places: on a keyboard that is not US, ask too. Lines that end in 2, 3 or 4 are for other
players at the same screen; leave them out.

## Camera
| Setting | What it does | Built in |
|---|---|---|
| `START_CAM_1` | camera a round starts with: 0 from the bike, 1 custom, 2 free, 3 fixed outside, 4 smart, 5 the server's | 1 |
| `START_FOV_1` | width of the view in degrees, 30 to 160 | 85 |
| `CAMERA_CUSTOM_BACK` | how far behind the bike | 20 |
| `CAMERA_CUSTOM_RISE` | how high above it | 19.5 |
| `CAMERA_CUSTOM_PITCH` | tilt; more below 0 looks down more | -0.75 |
| `CAMERA_CUSTOM_BACK_FROMSPEED`, `CAMERA_CUSTOM_RISE_FROMSPEED` | extra distance and height for each m/s of speed | 0.5, 0.4 |
| `CAMERA_CUSTOM_TURN_SPEED` | how fast it swings round after a turn; 0 or less: at once | 4 |
| `CAMERA_CUSTOM_TURN_SPEED_180` | times that after a quick turn back | 4 |
| `ALLOW_CAM_1_0` to `ALLOW_CAM_1_5` | 1: `SWITCH_VIEW` stops at that camera | 1 |
| `FLOOR_RED`, `FLOOR_GREEN`, `FLOOR_BLUE` | colour of the floor, 0 to 1 | 0.2 |

The original's own camera, closer and lower: `START_FOV_1 90`, `CAMERA_CUSTOM_BACK 6`, `CAMERA_CUSTOM_RISE 4`,
`CAMERA_CUSTOM_PITCH -.58`.

When you set the camera, also write `CAMERA_IMPORTED 1`, or the game may take the camera of Armagetron Experimental at the next
start. Leave `KEYS_IMPORTED 1` as it is.

## Afterwards
Ask the person to start the game, ride one round alone and try each key. Player Setup, Input Configuration in the menu shows the
keys the game understood. If something is wrong, close the game and put `user.cfg.bak` back.
