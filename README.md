# Armagetron Advanced v0.2.9-r

The 0.2.9 sty+ct+ap client, rebuilt small in Rust (the r). Build it with `cargo build --release` on Windows (GNU toolchain).

A Windows program in one file. Unzip, start `rcl.exe`. Windows may warn about it because it is not signed.

Menus, texts, font, gauges, minimap, console, cameras, arena, cycles, walls and sounds follow the source of
Armagetron Advanced 0.2.9-sty+ct+ap and use its own pictures, models and sounds.

**Settings and keys.** The first start takes the original's defaults, then every setting and key of the same name from
`%APPDATA%\Armagetron Experimental\config\user_3_1_utf8.cfg`, if that file exists. It is only read, never changed.
The camera is not in that file, so its settings (back, rise, pitch, field of view, glances) and the floor's colour come once from `settings_visual.cfg` and
`autoexec.cfg` in Experimental's own `config` folder. To read them again, set `CAMERA_IMPORTED 0` in `user.cfg`.
Afterwards the client keeps its own `user.cfg` next to the program. Delete that file to start over.

**Logins.** Players, Player Settings has the global ID and automatic login; Authentication in the in-game menu or `/login` in chat
logs in by hand. Passwords are kept only as you choose in the login menu, as hashes, in this client's own `user.cfg`: do not share
that file once you store one. Passwords stored by another client are not taken over.

`rcl.exe host:port` joins a server straight away.

## Other files, next to the program
- `settings.cfg`: Armagetron settings for local games, such as `CYCLE_RUBBER 5` or `MAP_FILE ...`.
- `maps/`: `.aamap.xml` files in their usual folders. Maps from servers are kept here too.
- `screenshots/`: made by the screenshot key.

- `plugins/`: plugins, one file or folder each. [PLUGINS.md](PLUGINS.md) says how to make them; `samples/` has three. With none on, the game is as it was.

## Not in it
Left out on purpose: split screen with players 2 to 4, and hosting a game for others. Riding alone against computer riders stays.

Not there (yet): moviepack, other languages, subcultures, first setup, tooltips,
recordings, controllers, the output rate setting, downloading a server's settings and config files, Linux and Mac.
Screen settings that no longer do anything (colour depth, Z buffer, check errors, resolution switching) are left out of the menu.
The computer riders carry the original names and colours but think with simpler rules of their own.

## Build and test
`cargo build --release` and `cargo test --release` (no crates are used).
The plugins' script language, Lua 5.4 in `src/lua`, is C, so a `gcc` is needed: MSYS2's mingw64 is found by itself, another one by its path in `RCL_CC`.
`python src/plug/test/packages.py folder`, then the tests with `RCL_PACKAGES=folder`, also reads a few hundred damaged plugins.
`rcl.exe --nettest host:port seconds` rides on a server without a window.
`rcl.exe --shot file.bmp seconds [--menu]` makes a picture without showing a window.

GPL-2.0-or-later, as a port of Armagetron Advanced; see COPYING.
