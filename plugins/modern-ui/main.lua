-- Modern UI: the in-game display, the scoreboard and the pages of its own.
-- Places and sizes are the fractions of the screen, x and y from -1 to 1, heights of 2.
local WHITE, MUTED, DARK = "#E6EDFA", "#ABBACF", "#26303F"
local PEN = WHITE
local kills, deaths = {}, {}

local function X(x) return (x + 1) * draw.width() / 2 end
local function Y(y) return (1 - y) * 540 end
local function text(x, y, h, s, side, colour, alpha)
  draw.text(X(x), Y(y) - h * 300, tostring(s), h * 600, colour or PEN, alpha or 1, side or "left")
end
local function rect(x1, y1, x2, y2, colour, alpha)
  draw.rect(X(x1), Y(y2), X(x2) - X(x1), Y(y1) - Y(y2), colour, alpha or 1)
end
local function cut(s, h, wide)
  if draw.text_width(s, h * 600) * 2 / draw.width() <= wide then return s end
  while #s > 0 and draw.text_width(s .. "...", h * 600) * 2 / draw.width() > wide do s = s:sub(1, -2) end
  return s .. "..."
end

-- kills come from the server's own lines, deaths from the game
local function count(t, name) t[name] = (t[name] or 0) + 1 end
function on_line(line)
  if line == "Resetting scores..." then kills, deaths = {}, {} return end
  local killer, rest = line:match("^(.-) core dumped (.+)$")
  if killer and rest:sub(1, 9) ~= "teammate " then count(kills, killer) end
end
function on_death(name) count(deaths, name) end

local function two(n) return (string.format("%.2f", n):gsub("%.?0+$", "")) end
-- what is left fades to red
local function bar(x, y, w, h, left, r, g, b)
  local k = left * left * (3 - 2 * left)
  local function mix(a, c) return math.floor((c + (a - c) * k) * 255 + 0.5) end
  rect(x, y, x + w, y + h, DARK)
  if left > 0 then rect(x, y, x + w * left, y + h, string.format("#%02X%02X%02X", mix(r, .98), mix(g, .24), mix(b, .28))) end
end

local function display(me)
  local base, value = -.923, -.86
  if game.shows("speed") then text(-.90, value, .049, me.speed and math.floor(me.speed) .. " m/s" or "- m/s") end
  local net = {}
  if game.shows("ping") then net[1] = math.floor(me.ping) .. " ms" end
  if game.shows("fps") then net[#net + 1] = game.fps() .. " fps" end
  text(-.90, base, .034, table.concat(net, "  /  "))
  local k = settings.get("size", 1)
  local w, y = .18 * k, base + .043 * k
  local at = .02 - w - .04
  if game.shows("rubber") then
    local left, most = me.rubber and 1 - me.rubber or 0, me.rubber_max or 0
    bar(at, y, w, .008 * k, left, .28, .82, .52)
    text(at, base, .034 * k, "rubber")
    if settings.get("values", false) then text(at + w, y + .034 * k, .030 * k, two(left * most) .. " / " .. two(most), "right") end
  end
  at = at + w + .08
  if game.shows("brake") then
    bar(at, y, w, .008 * k, me.brakes or 0, .42, .57, 1)
    text(at, base, .034 * k, "brake")
    if settings.get("values", false) then text(at + w, y + .034 * k, .030 * k, two(me.brakes or 0) .. " / 1", "right") end
  end
  if game.shows("score") then
    for i, v in ipairs { { me.score, "score" }, { kills[me.name] or 0, "kills" }, { deaths[me.name] or 0, "deaths" } } do
      local x = .91 - (4 - i) * .12
      text(x, value, .049, v[1])
      text(x, base, .034, v[2])
    end
  end
  if game.shows("fastest") then
    local f = game.fastest()
    if f then text(.55, -.693, .034, cut("fastest: " .. f.name .. "  " .. math.floor(f.speed) .. " m/s", .034, .40)) end
  end
  if game.shows("alive") then
    local friends, enemies, team = 0, 0, nil
    local all = game.players()
    for _, p in ipairs(all) do if p.own then team = p.team end end
    for _, p in ipairs(all) do if p.alive then
      if p.own or team ~= "" and p.team == team then friends = friends + 1 else enemies = enemies + 1 end
    end end
    text(.55, -.750, .034, "enemies: " .. enemies .. "  friends: " .. friends)
  end
end

local function corner()
  if game.shows("time") then
    local c = game.clock()
    local s = game.shows("time_24") and string.format("%02d:%02d", c.hour, c.minute)
      or string.format("%d:%02d %s", (c.hour + 11) % 12 + 1, c.minute, c.hour >= 12 and "pm" or "am")
    text(.93, .93, .034, s, "right")
  end
  if settings.get("hint", true) then text(.93, .870, .034, "esc / menu", "right") end
end

local function scoreboard()
  local all, teams, order = game.players(), {}, {}
  table.sort(all, function(a, b) if a.score ~= b.score then return a.score > b.score end return a.name < b.name end)
  for _, p in ipairs(all) do if p.team ~= "" then
    if not teams[p.team] then teams[p.team] = { name = p.team, score = 0, colour = p.team == p.name and p.colour or WHITE }; order[#order + 1] = teams[p.team] end
    teams[p.team].score = teams[p.team].score + p.score
  end end
  table.sort(order, function(a, b) if a.score ~= b.score then return a.score > b.score end return a.name < b.name end)
  -- as wide as on a screen of 4 to 3, in the middle
  local a = math.min(1, 1440 / draw.width())
  local rows = math.min(#all, 20)
  local rh, th = math.min(.064, 1.08 / math.max(1, rows)), math.min(.078, 1.08 / math.max(1, #order))
  local low = .46 - math.max(rh * rows, th * #order) - .10
  local l = -.84 * a
  rect(l - .05 * a, low - .02, .90 * a, .83, "#030508", .90)
  text(l, .76, .066, "scoreboard")
  text(l, .685, .034, "this match", "left", MUTED)
  local cols = { -.84, -.30, .04, .19, .34, .51, .69 }
  if #order > 0 then
    cols = { -.33, .025, .25, .37, .49, .62, .75 }
    text(l, .55, .036, "teams", "left", MUTED)
    text(-.415 * a, .55, .036, "score", "right", MUTED)
    rect(-.385 * a, low + .10, -.384 * a, .58, "#546678", .25)
    for i, t in ipairs(order) do
      local y, h = .46 - (i - 1) * th, math.min(.042, th * .65)
      rect(l - .012 * a, y - .012, l - .006 * a, y + .012, t.colour)
      text(l, y, h, cut(t.name, h, .32 * a), "left", t.colour)
      text(-.415 * a, y, h, t.score, "right", t.colour)
    end
  end
  for i, n in ipairs { "player", "team", "kills", "deaths", "score", "ping", "state" } do text(cols[i] * a, .55, .036, n, "left", MUTED) end
  for i = 1, rows do
    local p, y, x = all[i], .46 - (i - 1) * rh, cols[1] * a
    if p.own then rect(x - .025 * a, y - .030, x - .020 * a, y + .030, "#82ADCC") end
    rect(x - .012 * a, y - .010, x - .006 * a, y + .010, p.colour)
    text(x, y, .042, cut(p.name, .042, (#order > 0 and .31 or .49) * a), "left", p.colour)
    text(cols[2] * a, y, .038, p.team ~= "" and cut(p.team, .038, .19 * a) or "-", "left", teams[p.team] and teams[p.team].colour)
    text(cols[3] * a, y, .042, kills[p.name] or 0)
    text(cols[4] * a, y, .042, deaths[p.name] or 0)
    text(cols[5] * a, y, .042, p.score)
    text(cols[6] * a, y, .038, math.floor(p.ping), "left", MUTED)
    text(cols[7] * a, y, .036, p.alive and "riding" or "out", "left", MUTED)
  end
  text(l, low + .04, .034, #all .. " players  /  ping in ms", "left", MUTED)
end

function on_load() on_settings() end
function on_settings()
  draw.replace("hud", not settings.get("original", false))
  draw.replace("scores", true)
end
function on_frame_hud()
  PEN = WHITE
  if game.scores() then return scoreboard() end
  if draw.ink() then PEN = "#1C2430" end
  local me = game.me()
  if settings.get("original", false) or not me then return end
  if game.shows("hud") then display(me) corner() end
end
-- outside a game the menus stand on a calm dark ground; over a game the client darkens the picture itself
function on_frame_menu()
  if not game.time() then draw.rect(0, 0, draw.width(), 1080, "#070808") end
end

function on_menu(page)
  if page == "meters" or page == "" then
    menu.number("meter size", "size", 1, .5, 2, .25)
    menu.toggle("exact values", "values", false)
    menu.toggle("original gauges", "original", false)
    menu.toggle("menu hint", "hint", true)
    return
  end
  if page == "help" then
    menu.page("speed & control", "speed")
    menu.page("turn timing", "turns")
    menu.page("rubber & wall contact", "rubber")
  elseif page == "speed" then
    menu.text("ride parallel to a trail to gain speed. your own trail works too;")
    menu.text("a narrow gap between two trails can give a stronger boost.")
    menu.text("")
    menu.text("more speed means less time to react. hold brake to slow down.")
    menu.text("limited brakes recharge when released.")
    menu.text("")
    menu.text("speed and braking depend on the server.")
  elseif page == "turns" then
    menu.text("a server sets the shortest time between turns. at higher speeds")
    menu.text("you cover more distance in that time. leave enough room.")
    menu.text("")
    menu.text("practise r-r-r-l or l-l-l-r to reverse alongside your trail.")
    menu.text("extra turn keys can help; one for each direction also works.")
  elseif page == "rubber" then
    menu.text("rubber briefly slows your bike near a wall. it buys time to turn,")
    menu.text("but cannot carry you through a trail.")
    menu.text("")
    menu.text("turn away before it runs out, then let it recover.")
    menu.text("how much you have, and how fast it recovers, depends on the server.")
  end
end
