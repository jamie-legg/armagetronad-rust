function on_menu(page)
  menu.toggle("Show the speed:", "speed", true)
  menu.number("Size:", "size", 40, 20, 100, 5)
  menu.choice("Side:", "side", "right", { "left", "right" })
  menu.key("speed")
end

function on_action(name)
  settings.set("speed", not settings.get("speed", true))
end

function on_frame_hud()
  local me = game.me()
  if not (me and me.alive and settings.get("speed", true)) then return end
  local left = settings.get("side", "right") == "left"
  draw.text(left and 40 or draw.width() - 40, 500, string.format("%.0f", me.speed),
    settings.get("size", 40), "#FFFFFF", 1, left and "left" or "right")
end
