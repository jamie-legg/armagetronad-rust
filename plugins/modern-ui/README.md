# Retrocycles competitive plugin

This ports Ellis's competitive client at **8a573fb0** to the Rust plugin system.
It includes the original replay artwork, Manrope, compact menus, focus motion,
account/rank/flag/medal artwork, camera and wall galleries, sound bank, HUD,
scoreboard, server-browser presentation and personal pages.

## Install

Use the companion Rust build from this branch: the plugin requires **API 3**.
The earlier API 2 executable cannot provide its layout, font metrics, canvas
pages or scoped account storage. Existing API 2 plugins still work in this build.

1. Extract the portable build into a new folder and run `Launch.cmd`, or place
   `modern-ui.rclp` in `plugins/` beside the companion `rcl.exe`.
2. For a manual install, open **Plugins**, select **retrocycles competitive**,
   review its permissions and enable it. The portable preview enables it already.
3. Plugin management then lives in **settings > plugins**. Disable it there to
   return to the Rust client's original presentation.

Keep an existing installation's `user.cfg`; do not replace it with the preview's
clean configuration. Start in a separate folder when comparing clients.

## Controls and choices

- Menus support keyboard, mouse hover/click, scrolling and typed numeric values.
  Tab reaches the home account button. Enter applies a typed number; Esc cancels.
- **settings > visuals > display** selects small/normal type. The plugin's own
  page has a motion switch; Windows menu-animation preferences also apply.
- Camera/wall galleries preview on hover or keyboard selection. Select a choice,
  then press its apply row. Current and pending are shown separately.
- **settings > sound** selects modern, legacy or off. Modern uses the competitive
  client's actual audio files, including its global death hitmarker.
- HUD controls include independent brake/rubber values, four meter sizes and
  modern/legacy gauges. Watched-rider resources stay separate from local K/D.
- The browser searches servers and players; favourites stay first. `/` focuses
  search, Esc clears a nonempty search, and Back leaves the browser.
- Personal pages use the existing read-only client API. Sign in opens browser
  approval; this plugin stores only its own token in Windows Credential Manager.
  Leaving the sign-in page cancels pending approval. Public leaderboards do not
  require sign-in. Missing statistics remain missing, not zero.

## Build and provenance

`ASSETS.json` pins the source revision and directly copied asset hashes.
`CREDITS.txt`, `OFL.txt` and `data/*origin*.json` retain the original attributions.

From the repository root:

```sh
python tools/build_competitive_ui.py --check
python tools/plugin.py pack plugins/modern-ui
cargo build --release
cargo test --release
```

Use the GNU Windows Rust toolchain described in the repository README. The Lua
sources live under `tools/competitive_*.lua`; do not hand-edit generated main.lua.
The generator indexes straight runs in the unchanged recording and caches their
line buffers. The sampler skips redundant points within those runs;
the C++ sampler fixture checks raw counts, path length and rider positions.

## Scope of parity

This is a presentation port onto the Rust engine. The companion host changes are
needed to reproduce features that the original plugin API could not express.
The C++ client's Steam/folder import wizard and animated Windows executable icon
are not ported. Camera presets set ten supported Rust camera fields; five C++
glance fields have no equivalent in this host. The Rust font atlas also rasterizes
differently from C++ DirectWrite. Do not claim byte-for-byte or pixel-for-pixel
identity, or identical game/camera simulation, on the strength of this skin.

See `docs/competitive-ui-validation.md` in the repository for the checked build,
visual evidence and remaining native Windows acceptance checks.
