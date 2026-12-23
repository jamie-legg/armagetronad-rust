# Making plugins

With no plugin on, the client is the 0.2.9 game as it always was, plus one entry in the main menu: **Plugins**.
A plugin changes how the game looks, sounds and is set up, or adds pages and things on the screen. It never rides for you.

## Start in two minutes
1. Copy `samples/sample-ui` into a folder `plugins` next to `rcl.exe`, so that there is `plugins/sample-ui/plugin.json`.
2. Start the game, open **Plugins**, choose the sample and switch it on.
3. Change a file, then use **Load Again** on that page. What is wrong with a plugin stands on its page, and in the console.

To share it, `python tools/plugin.py pack plugins/my-plugin` makes `my-plugin.rclp`, one file that goes into the same folder.
`rcl.exe --plugin-check my-plugin.rclp` reads it as the game would and says what is wrong.

## What is in one
Every file but `plugin.json` is optional, and one plugin may have all of them.

| File | What it does |
| --- | --- |
| `plugin.json` | who made it and what it may do |
| `textures/<name>.png` | a picture in place of the game's: `font`, `font_extra`, `font_s`, `floor`, `floor_a`, `floor_b`, `rim_wall`, `dir_wall`, `sky`, `shadow`, `title`, `cycle_body`, `cycle_wheel`. 2048 pixels a side at most |
| `sound/<name>.wav` | `engine` (a loop, faster with speed), `turn`, `spark`, `explosion`. 8 or 16 bit, 8,000 to 48,000 Hz |
| `menus.txt` | menus in place of the game's menus of the same name. The game's own are in `src/menus.txt`, in the same format |
| `language.txt` | a line `name<tab>text` changes a text. The names are those in `src/lang.txt`; new ones are for your menus |
| `style.json` | menu colours `title`, `text`, `selected`, `help`, `arrows` as `"#RRGGBB"`, and `"mouse": true` for a mouse in the menus |
| `presets/<name>/` | a choice on the plugin's page. Holds any of: `settings.cfg`, `textures/`, `sound/`, `style.json` |
| `main.lua` | a script |

**A font** is a picture with 16 letters in a row. `python tools/plugin.py font MyFont.ttf plugins/my-plugin` makes all three from a font file
(it needs `pip install pillow`). Letters keep the game's width, so a font whose letters are all as wide works best. Check that its licence lets you share it.

**Walls** are `dir_wall` (the cycles') and `rim_wall` (the arena's). To offer several, put each in a preset of its own.

**`settings.cfg`** in a preset has lines as in `user.cfg`: camera, what the HUD shows and where, sparks, sky, floor colours, sounds, and keys as `KEYBOARD` lines.
Names, logins, the window and the network are not a preset's business. Choosing another preset, or switching the plugin off, brings the player's own settings back, except what they changed since.

**In `menus.txt`**, `! plug:my-plugin a_text a_help` opens your page and `! plug:my-plugin:top a_text a_help` the page `top` of it. **Plugins** is always in the main menu, added at its end if you leave it out.

### plugin.json
| Name | |
| --- | --- |
| `id` | 2 to 40 of `a-z`, `0-9`, `-`; the folder's or file's name |
| `name`, `author`, `licence`, `summary` | what players see; all needed |
| `version` | three numbers, `"1.0.0"` |
| `api` | `2` |
| `permissions` | what the script uses, from the list below. Players see them before they switch it on |
| `hosts` | the sites it talks to, with the permission `web` |
| `needs` | plugins that have to be on too: `["other-plugin 1.2.0"]`, that version or newer |
| `actions` | things a player can put on a key: `[{ "id": "queue", "name": "Join the queue" }]` |

**Packs.** A plugin with only `needs` is a pack: switching it on switches those on. Plugins apply in the order they were switched on;
where two change the same thing, the later one counts.

## Scripts
Lua 5.4, with `string`, `table`, `math` and the basic functions. No files, no programs, no loading of other code. Texts are Latin-1: one byte is one letter.

The game calls these functions if your script has them:

| Function | When |
| --- | --- |
| `on_load()` | it was switched on |
| `on_tick()` | once a second |
| `on_menu(page)` | a page of yours is opened; `""` is the first |
| `on_settings(name)` | the player changed a row of your page |
| `on_action(id)` | a key for one of your actions was pressed |
| `on_round_start()`, `on_round_end()` | |
| `on_death(name, own)` | a cycle is gone; `own` is true for the player's |
| `on_frame_hud()`, `on_frame_menu()` | every frame, over the game or beneath the menu. The only place to draw; needs `hud` |
| `on_chat_show(name, line)` | before a chat line is shown. Return `false` to hide it or a text to show instead; needs `chat` |

What a script can call, by permission:

| Permission | Functions |
| --- | --- |
| none | `log(text)`, `plugin.id`, `plugin.version`, `plugin.has(id)`, `json.encode(table)`, `json.decode(text)` (nil if it is not JSON) |
| `hud` | `draw.text(x, y, text, size, colour, alpha, "left"/"centre"/"right")`, `draw.text_width(text, size)`, `draw.rect(x, y, w, h, colour, alpha)`, `draw.line(x1, y1, x2, y2, width, colour, alpha)`, `draw.image(file, x, y, w, h, alpha)`, `draw.width()`, `draw.height()` |
| `game` | `game.time()`, `game.fps()`, `game.me()` with `name, alive, score, ping, speed, rubber, brakes`, `game.players()` with `name, team, score, alive, own, colour` |
| `settings` | `settings.get(name, default)`, `settings.set(name, value)`: true, false, numbers and texts, kept between starts |
| `menu` | In `on_menu` only: `menu.text(text)`, `menu.button(text, function)`, `menu.page(text, page)`, `menu.key(action)`. With `settings` too: `menu.toggle(text, name, default)`, `menu.number(text, name, default, min, max, step)`, `menu.choice(text, name, default, list)`, `menu.input(text, name, default, letters)`. Anywhere: `menu.refresh()` builds the open page again |
| `sound` | `sound.play(file, volume)`, a `.wav` of yours |
| `web` | `web.get(address, function(status, body), token)`, `web.post(address, table, function(status, body), token)`, `web.open(address)` |
| `server` | `server.address()`, `server.ticket()` |
| `join` | `server.join("host:port")` |
| `practice` | `practice.cycles()` with `name, own, alive, x, y, dx, dy, speed`. Such a plugin is off on servers |

The screen is 1080 high and `draw.width()` wide, from the top left. A colour is `"#RRGGBB"`. `rubber` and `brakes` go from 0 to 1.

**The web.** Only `https://`, only your `hosts`, no redirects. `status` is 0 if there was no answer. A `token` is sent as `Authorization: Bearer`. 60 requests a minute, 4 at a time, 512 KB an answer, 15 seconds.
`web.open` and `server.join` work only when the player presses a button or key of yours.
While you build a site, `localhost:8090` works as a host if the game is started with `RCL_PLUGINS_DEV=1` set. `python tools/plugin.py site` is one for `samples/sample-ranked`.

**Limits.** 8 ms a call (50 for `on_load`), half a millisecond a frame on average, 32 MB of memory, 2,000 things drawn a frame, 60 rows, 64 settings of 200 letters.
A script that goes over them, or has an error, is switched off with the reason on its page. Nobody else's plugin or game is touched.

## Servers
| What the server sends | |
| --- | --- |
| `RCL_PLUGINS_LEVEL` | 2 all plugins (as without the setting), 1 only reviewed ones, 0 none |
| `RCL_PLUGINS_WANTED` | `rclva 1.0.0, other 2.1.0`: the client tells a player who lacks them |
| `RCL_PLUGINS_TICKET` | a text for `server.ticket()`, different for each player |

A server has to know these to send them, as it does its other game settings. Ordinary 0.2.9 servers do not, so there all plugins work. In the RCL C++ server
`RCL_PLUGINS 0` (or 1, 2) sends the first; the other two have no server yet.

**Verified access has to be decided on the server.** Everything on a player's PC can be changed by that player, this client and its plugins included, and so can what
they say about themselves. So a plugin never says "this one is verified". It hands the server's ticket to your site, with the player's sign-in; the site decides and tells
the server. The two settings above are also only a wish: a changed client can ignore them.
