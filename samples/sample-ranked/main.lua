-- A real one names its own site, "https://api.example.com", here and in plugin.json.
local site = "http://localhost:8090"
local top, state, match, polls = nil, "Not in the queue.", nil, 0

local function load_top()
  web.get(site .. "/top", function(status, body)
    local t = status == 200 and json.decode(body)
    top = t and t.players or {}
    menu.refresh()
  end)
end

local function ask()
  web.post(site .. "/queue", { name = settings.get("name", "") }, function(status, body)
    local t = status == 200 and json.decode(body)
    if t and t.server then match, state = t.server, "A match is ready."
    elseif t then state = "In the queue: " .. t.waiting
    else state, polls = "The site did not answer.", 0 end
    menu.refresh()
  end)
end

function on_menu(page)
  if page == "top" then
    if not top then menu.text("Loading") load_top() return end
    for i, p in ipairs(top) do menu.text(i .. ". " .. p.name .. "  " .. p.rating) end
    return
  end
  menu.input("Name:", "name", "", 16)
  menu.text(state)
  if match then menu.button("Join the match", function() server.join(match) match = nil end)
  elseif polls > 0 then menu.button("Leave the queue", function() polls, state = 0, "Not in the queue." end)
  else menu.button("Join the queue", function() polls = 1 ask() end) end
  menu.page("Leaderboard", "top")
end

function on_tick()
  if polls == 0 or match then return end
  polls = polls + 1
  if polls % 5 == 0 then ask() end
end

function on_frame_hud()
  if match then draw.text(draw.width() / 2, 200, "A match is ready", 40, "#FFFFFF", 1, "centre") end
end

-- A server that asks for verified access gives each player a ticket. The plugin hands it to its
-- site together with the player's sign-in; the site tells the server. The client decides nothing.
function on_round_start()
  local ticket, token = server.ticket(), settings.get("token")
  if ticket and token then web.post(site .. "/verify", { ticket = ticket }, function() end, token) end
end
