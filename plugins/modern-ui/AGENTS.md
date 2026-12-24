# Competitive interface reference

This plugin ports Ellis's **competitive** native client at
`8a573fb04c905761c93d4f35ca70fadcbcff2303` (`rcl/personal-hub`).
Use that revision in `37715/retrocycles` / `jamie-legg/retrocycles-rcl-client`.
The older RCL pastel/night redesign is not the reference.

- Keep exact source artwork, audio, replay data, menu geometry and interaction.
- Edit `tools/competitive_{hud,pages,personal,replay}.lua`; generate `main.lua`
  with `python tools/build_competitive_ui.py`. Check with `--check`.
- `tools/competitive_assets.py <reference checkout>` requires the pinned HEAD;
  preserve ASSETS.json and the original provenance/credits.
- Keep the original Rust client unchanged when the plugin is disabled. Generic
  host extensions are documented in PLUGINS.md; this plugin requires API 3.
- Do not infer kills from score changes, invent personal results, ship test
  identities, or put account credentials in settings, logs or distributables.
- Validate native Windows rendering/input/audio and browser-approved sign-in
  before claiming full parity. Wine screenshots and protocol tests are evidence,
  not proof of identical Windows behaviour.
