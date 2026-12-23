-- RCLVA: tells the league's site which player is behind a server's ticket. It decides nothing:
-- the site checks the sign-in and the ticket, and the server decides who plays.
--
-- What it sends: when the player links this PC, nothing but the request; on a server that hands
-- out tickets, the ticket, the address of the server and this PC's token. Nothing about the PC.
local site = "https://retrocyclesleague.com/api/rclva/v1"

-- The league's site has no RCLVA yet. Until it has, this page says so and nothing is sent.
local connected = false

local link             -- { code, url, device, left, every } while the player confirms on the site
local note = ""        -- what the last answer meant
local sent, answer     -- the last ticket handed over, and what the site said of it
local wait = 0         -- seconds until a ticket is handed over again

local function say(text) note = text menu.refresh() end
local function parsed(status, body) return status == 200 and json.decode(body) or nil end

local function forget(why)
  settings.set("token", "") settings.set("player", "")
  sent, answer = nil, nil
  say(why)
end

local function start()
  if link then return end
  note = "Asking the site for a code"
  web.post(site .. "/link", {}, function(status, body)
    local t = parsed(status, body)
    -- the page to open has to be the site's own
    if t and type(t.code) == "string" and type(t.device) == "string" and type(t.url) == "string"
      and t.url:sub(1, #"https://retrocyclesleague.com/") == "https://retrocyclesleague.com/" then
      link = { code = t.code, url = t.url, device = t.device, left = 600, every = 0 }
      say("")
    else say("The site did not answer. Try again later.") end
  end)
end

local function poll()
  web.post(site .. "/link/status", { device = link.device }, function(status, body)
    local t = parsed(status, body)
    if not link or not t then return end
    if t.state == "active" and type(t.token) == "string" then
      settings.set("token", t.token) settings.set("player", tostring(t.player or ""))
      link = nil say("This PC is linked.")
    elseif t.state == "refused" or t.state == "expired" then link = nil say("The code was not confirmed.") end
  end)
end

local function vouch(ticket, token)
  sent, wait, answer = ticket, 30, "asking"
  web.post(site .. "/ticket", { ticket = ticket, server = server.address() }, function(status, body)
    if sent ~= ticket then return end
    local t = parsed(status, body)
    if status == 401 then return forget("This PC was removed on the site. Link it again to play on private servers.") end
    if t and t.state == "ok" then answer = "ok"
    elseif t and t.state == "no" then answer = tostring(t.reason or "not on the list")
    else sent, answer = nil, "the site did not answer, asking again" end
    menu.refresh()
  end, token)
end

function on_tick()
  if not connected then return end
  if wait > 0 then wait = wait - 1 end
  if link then
    link.left, link.every = link.left - 1, link.every + 1
    if link.left <= 0 then link = nil say("The code ran out.")
    elseif link.every % 3 == 0 then poll() end
  end
  local ticket, token = server.ticket(), settings.get("token", "")
  if not ticket then sent, answer = nil, nil
  elseif token ~= "" and ticket ~= sent and wait == 0 then vouch(ticket, token) end
end

function on_menu()
  if not connected then
    menu.text("Preview: not connected to the league's site yet.")
    menu.text("Nothing is sent, and no server asks for it.")
    menu.text("Later you link this PC here with your league sign-in, and private tournament servers let you in.")
    return
  end
  local token = settings.get("token", "")
  if link then
    menu.text("Code: " .. link.code)
    menu.text("Sign in on the site, check the code and click Verify.")
    menu.button("Open the site", function() web.open(link.url) end)
    menu.button("Cancel", function() link = nil menu.refresh() end)
  elseif token ~= "" then
    menu.text("Linked as: " .. settings.get("player", ""))
    if answer == "ok" then menu.text("This server: the site has told it who you are.")
    elseif answer then menu.text("This server: " .. answer)
    elseif server.ticket() == nil then menu.text("This server: does not ask") end
    menu.button("Your PCs, and removing one", function() web.open("https://retrocyclesleague.com/account/devices") end)
    menu.button("Unlink this PC", function()
      web.post(site .. "/unlink", {}, function() end, token)
      forget("This PC is no longer linked.")
    end)
  else
    menu.text("Private tournament servers let in players the league knows.")
    if server.ticket() then menu.text("This server asks who you are.") end
    menu.button("Link this PC", start)
  end
  if note ~= "" then menu.text(note) end
end
