{
  widgets = { statusbar = true, monitor = false, minimap = false }, scrollbar = true,
  window = { opacity = 1.0, blur = false }, padding = { x = 18, y = 14 },
  effects = { cursor_animation = false, cursor_trail = false, cursor_blink = true },
  cursor = { shape = "block", radius = 0, opacity = 1.0, pulse = false, blink_interval = 600 },
  ui = { panel = { radius = 0, padding = 6, opacity = 1.0 }, palette = { position = "bottom" },
    title = { align = "left", padding = 10, format = "[ {title} ]",
    icons = { line = 3, round = false, backdrop_radius = 0, backdrop_opacity = 0.18 },
    buttons = {
      { action = "minimize", icon = "M6 17H18" },
      { action = "maximize", icon = "M6 6H18V18H6ZM6 9H18" },
      { action = "close", icon = "M7 7L17 17M17 7L7 17" } } } },
}
