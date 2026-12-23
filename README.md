# Armagetron Advanced v0.2.9-r

A client for the light-cycle game [Armagetron Advanced](https://www.armagetronad.org), for Windows: the 0.2.9 sty+ct+ap client rebuilt small in Rust (the r).
It plays on the same servers as the original, and alone against computer players. It is one program file without an installer.
A separate project, not made by the Armagetron Advanced team. It is young: expect bugs, and please report them.

[Build it](#build-and-test) · [Plugins](PLUGINS.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Credits and licences](CREDITS.md)

Start `rcl.exe` from a folder of its own; it keeps its files there. Windows may warn about it because it is not signed.

Menus, texts, font, gauges, minimap, console, cameras, arena, cycles, walls and sounds follow the source of
Armagetron Advanced 0.2.9-sty+ct+ap and use its own pictures, models and sounds.

**Settings and keys.** The first start takes the original's defaults (its cursor keys set; the camera is this client's own), then every setting and key of the same name from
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
Left out on purpose: split screen with players 2 to 4, and hosting a game for others. Playing alone against computer players stays.

Not there (yet): moviepack, other languages, subcultures, first setup, tooltips,
recordings, controllers, the output rate setting, downloading a server's settings and config files, Linux and Mac.
Screen settings that no longer do anything (colour depth, Z buffer, check errors, resolution switching) are left out of the menu.
The computer players carry the original names and colours but think with simpler rules of their own.

## Size and speed, against the original
Measured on 23 December 2026 on one PC (RTX 3090, i9-10900K, Windows 11), three runs each, middle value. The original is
0.2.9-sty+ct+ap built from source with optimisation. Both ran in a hidden 1280x720 window with sync and sound off.
Frames a second are being measured again: the first figures were unfair, because our test code slowed the original down by about a fifth.

| | This client | Original |
|---|---|---|
| Program with its files | 2.3 MB in one file | 7.8 MB (the official release 0.2.9.1.0) |
| Start to menu | 0.40 s | 0.46 s |
| Start a local game, 1 opponent / 15 | 3 / 12 ms | 20 / 24 ms |
| Key to finished picture, 1 opponent / 15 | 0.32 / 0.55 ms | 0.54 / 0.66 ms |
| Memory | 97 MB | 105 MB |
| Server list, 110 test servers at 40 ms: list open / 100 known | 0.5 / 0.8 s | 1.5 / 4.5 s |
| Join an empty test server at 40 ms: whole game received | 0.3 s | 1.1 s |
| Same, until the bike is there (the server decides) | 1.9 s | 2.1 s |
| Graphics card busy at 240 frames a second, both at 210 MHz | 17 to 21% | 24 to 35% |

**Lag.** On a test line of 105 ms both clients show other players equally far behind (the lag-o-meter's size: 75 and 73 ms of travel), as that is
the way from the server to you. One thing differs on purpose: a turn is sent a second time in the next packet, about 17 ms later, so a lost packet delays it by that much and not by
the 175 ms both needed to notice the loss. The copy has the same message number, so the server uses only the first to arrive.

Plugins made the program bigger: it was 1.65 MB before them. Its speed did not change.

Without a frame limit the client draws as many pictures as it can, and that keeps the graphics card
busy for nothing. While really being played it was seen at about 210 W, Experimental at about 45 W; why it is that much is not
known yet, as the hidden test shows 44 W for both. `MAX_FPS 240` in `user.cfg` or the console sets a limit (0: none); a key then
shows about 4 ms later.

## Build and test
You need 64-bit Windows and two things:

1. [Rust](https://rustup.rs) with the GNU toolchain: `rustup toolchain install stable-x86_64-pc-windows-gnu`
2. A `gcc` for the plugins' script language, Lua 5.4 in `src/lua`: install [MSYS2](https://www.msys2.org), then in its shell `pacman -S mingw-w64-x86_64-gcc`.
   It is found by itself in `C:\msys64`; name another one by its path in `RCL_CC`.

Then, in this folder:

```
cargo +stable-x86_64-pc-windows-gnu build --release
cargo +stable-x86_64-pc-windows-gnu test --release
```

The program is `target\release\rcl.exe`. It needs no other file. No crates are used, so nothing else is downloaded.

For testing without a window:

`python src/plug/test/packages.py folder`, then the tests with `RCL_PACKAGES=folder`, also reads a few hundred damaged plugins.
`rcl.exe --nettest host:port seconds` rides on a server without a window.
`rcl.exe --shot file.bmp seconds [--menu]` makes a picture without showing a window.
`--script "0.5 k13;0.8 thi"` presses keys on that hidden window, `--trace file` notes where every player is drawn.
`rcl.exe --bench file` rides for a few seconds and writes how long each step took.

## Licence
GPL-2.0-or-later, as a port of Armagetron Advanced; see [COPYING](COPYING) and [CREDITS.md](CREDITS.md).
