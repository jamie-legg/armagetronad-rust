# Contributing

The aim is the 0.2.9 sty+ct+ap client in small code: same look, menus, texts, settings and feel. Where the two differ and the README does not say
it is on purpose, that is a bug, and the original's source decides.

- **Bugs:** open an issue. Never attach `user.cfg`, it can hold a stored login. Security problems go through [SECURITY.md](SECURITY.md).
- **Larger changes:** open an issue first, so that nobody writes something that will not be taken.
- **A plugin may be enough:** looks, sounds, menus, presets and extra pages do not need a change to the client, see [PLUGINS.md](PLUGINS.md).

## Rules for code
- No crates. The only C is Lua in `src/lua`; changes to it are marked `RCL:`.
- Everything from a server, a map or a plugin is untrusted. A panic closes the game, so check lengths and numbers; `math::hold` instead of `clamp`
  for bounds that come from outside. Add a test with the bad input.
- Nothing may help a player ride: no automatic turns, and nothing shown that the original keeps from the player.
- `cargo test --release` passes. Behaviour that changed has a test.
- Pictures, models and sounds need a known origin and a licence that fits the GPL. Add them to [CREDITS.md](CREDITS.md).

Contributions are under GPL-2.0-or-later, like the rest.

## Where things are
| | |
|---|---|
| `net.rs`, `wire.rs`, `login.rs`, `browser.rs` | protocol, connection, logins, server list |
| `sim.rs`, `local.rs`, `map.rs`, `settings.rs` | cycles, walls and rubber; local games; arenas; server settings |
| `scene.rs`, `hud.rs`, `camera.rs`, `render.rs`, `gl.rs`, `tex.rs`, `text.rs` | what is drawn |
| `menu.rs`, `cfg.rs`, `binds.rs`, `win.rs`, `audio.rs`, `main.rs` | menus, the player's settings, keys, window, sound, the program |
| `plug/`, `lua/` | plugins: packages, signed list, sandbox |
| `*.txt`, `defaults.cfg` | the original's texts, menus and defaults |
